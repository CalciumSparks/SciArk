//! M4.3 协作网络页：本机身份、局域网发现、主机会话、授权与只读摘要。
//!
//! 页面不持有任何密钥以外的协议逻辑：发现包在 `discovery`，配对与签名摘要
//! 在 `host`，wire 类型与签名在 `crate::lan`。core 只存非密钥记录，因此本页
//! 在 `--fixture` 或 core < 0.14.0 时给出明确提示而不是伪造数据。

pub mod discovery;
pub mod host;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{
    glib, Box as GtkBox, Button, DropDown, Entry, Label, ListBox, Orientation, ScrolledWindow,
    SpinButton, TextView,
};

use crate::app::AppState;
use crate::backend::{
    LanAccount, LanDevice, LanGrant, LanIdentity, LanImportGrant, ProjectSummary,
    LAN_AUDIT_DEFAULT_LIMIT, LAN_AUDIT_MAX_LIMIT, LAN_INVITE_DEFAULT_TTL_MINUTES, LAN_INVITE_MAX_TTL_MINUTES,
    LAN_INVITE_MIN_TTL_MINUTES, LAN_ROLE_OWNER, LAN_ROLE_PARTICIPANT,
};
use crate::format;
use crate::lan as proto;

use self::discovery::{LocalConfig, PeerView};
use self::host::HostSession;

/// 协作页的控件与本地状态。
pub struct LanPage {
    state: Rc<AppState>,
    device: RefCell<Option<LanDevice>>,
    account: RefCell<Option<LanAccount>>,
    peers: RefCell<Vec<PeerView>>,
    selected_peer: RefCell<Option<PeerView>>,
    grants: RefCell<Vec<LanGrant>>,
    selected_grant: RefCell<Option<LanGrant>>,
    projects: Vec<ProjectSummary>,
    host: RefCell<Option<Rc<HostSession>>>,

    device_entry: Entry,
    email_entry: Entry,
    display_entry: Entry,
    identity_status: Label,
    host_status: Label,
    host_port: Label,
    device_save: Button,
    account_save: Button,
    account_clear: Button,

    peer_list: ListBox,
    peer_status: Label,
    join_code: Entry,
    manual_host: Entry,
    manual_port: Entry,
    join_button: Button,
    join_status: Label,

    project_combo: DropDown,
    ttl_spin: SpinButton,
    invite_button: Button,
    invite_code: Label,
    invite_status: Label,

    grant_list: ListBox,
    grant_status: Label,
    revoke_button: Button,
    transfer_button: Button,

    summary_view: TextView,
    summary_status: Label,
    summary_button: Button,

    audit_list: ListBox,
    audit_status: Label,
    audit_refresh: Button,
    page_refresh: Button,
    page_status: Label,
}

/// `workspace::module_page` 的入口。
pub(crate) fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &GtkBox) {
    let projects = state.projects.borrow().clone();

    let intro = Label::new(Some(
        "在同一局域网内发现彼此，用 8 位邀请码配对；配对后对端只能读取课题摘要，不能改数据、取 PDF 或批注。",
    ));
    intro.add_css_class("muted");
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    parent.append(&intro);

    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_homogeneous(true);
    parent.append(&row);

    let (identity_panel, identity_body) = panel("本机身份");
    let device_entry = entry("lan-device-name", "设备名");
    let device_save = named_button("lan-device-save", "保存设备名");
    identity_body.append(&field_row("设备名", &device_entry, Some(&device_save)));

    let email_entry = entry("lan-email", "you@example.com");
    let display_entry = entry("lan-display-name", "显示名（可空）");
    let account_save = named_button("lan-account-save", "保存账号");
    let account_clear = named_button("lan-account-clear", "清除");
    identity_body.append(&field_row("邮箱", &email_entry, Some(&account_save)));
    identity_body.append(&field_row("显示名", &display_entry, Some(&account_clear)));

    let identity_status = status_label("等待 core 身份…");
    identity_body.append(&identity_status);
    let identity_note = Label::new(Some(
        "设备名与邮箱只用于局域网标签；host 节点会通过广播暴露设备名、可选邮箱与课题数量。",
    ));
    identity_note.add_css_class("muted");
    identity_note.set_wrap(true);
    identity_note.set_xalign(0.0);
    identity_body.append(&identity_note);
    row.append(&identity_panel);

    let (discovery_panel, discovery_body) = panel("局域网发现");
    let peer_list = ListBox::new();
    peer_list.set_widget_name("lan-peer-list");
    peer_list.set_selection_mode(gtk::SelectionMode::Single);
    let peer_scroll = ScrolledWindow::new();
    peer_scroll.set_min_content_height(180);
    peer_scroll.set_child(Some(&peer_list));
    discovery_body.append(&peer_scroll);

    let manual_row = GtkBox::new(Orientation::Horizontal, 8);
    let manual_host = entry("lan-manual-host", "直连主机地址（可选）");
    let manual_port = entry("lan-manual-port", "端口");
    manual_port.set_width_chars(7);
    manual_row.append(&manual_host);
    manual_row.append(&manual_port);
    discovery_body.append(&manual_row);

    let join_row = GtkBox::new(Orientation::Horizontal, 8);
    let join_code = entry("lan-peer-code", "8 位邀请码");
    join_code.set_width_chars(12);
    let join_button = named_button("lan-join", "加入所选设备");
    join_row.append(&join_code);
    join_row.append(&join_button);
    discovery_body.append(&join_row);

    let peer_status = status_label("UDP 47899 · 3 秒广播 · 15 秒过期");
    discovery_body.append(&peer_status);
    let join_status = status_label("");
    discovery_body.append(&join_status);
    row.append(&discovery_panel);

    let (host_panel, host_body) = panel("主机会话");
    let host_row = GtkBox::new(Orientation::Horizontal, 8);
    let labels: Vec<&str> = projects.iter().map(|item| item.title.as_str()).collect();
    let project_combo = DropDown::from_strings(&labels);
    project_combo.set_widget_name("lan-project");
    project_combo.set_hexpand(true);
    let active = projects
        .iter()
        .position(|item| item.id == project.id)
        .unwrap_or(0);
    if !projects.is_empty() {
        project_combo.set_selected(active as u32);
    }
    host_row.append(&project_combo);
    let ttl_spin = SpinButton::with_range(
        LAN_INVITE_MIN_TTL_MINUTES as f64,
        LAN_INVITE_MAX_TTL_MINUTES as f64,
        5.0,
    );
    ttl_spin.set_widget_name("lan-ttl");
    ttl_spin.set_value(LAN_INVITE_DEFAULT_TTL_MINUTES as f64);
    host_row.append(&ttl_spin);
    let invite_button = named_button("lan-invite-create", "创建邀请");
    host_row.append(&invite_button);
    host_body.append(&host_row);

    let code_row = GtkBox::new(Orientation::Horizontal, 12);
    let invite_code = Label::new(Some("--------"));
    invite_code.set_widget_name("lan-invite-code");
    invite_code.add_css_class("workspace-title");
    invite_code.set_selectable(true);
    code_row.append(&invite_code);
    let host_port = Label::new(Some("主机未启动"));
    host_port.set_widget_name("lan-host-port");
    host_port.add_css_class("muted");
    code_row.append(&host_port);
    host_body.append(&code_row);

    let invite_status = status_label("邀请码只显示一次，5–1440 分钟内有效。");
    host_body.append(&invite_status);
    let host_status = status_label("主机会话等待身份加载。");
    host_body.append(&host_status);
    parent.append(&host_panel);

    let lower = GtkBox::new(Orientation::Horizontal, 12);
    lower.set_homogeneous(true);
    parent.append(&lower);

    let (grant_panel, grant_body) = panel("授权");
    let grant_list = ListBox::new();
    grant_list.set_widget_name("lan-grant-list");
    grant_list.set_selection_mode(gtk::SelectionMode::Single);
    let grant_scroll = ScrolledWindow::new();
    grant_scroll.set_min_content_height(170);
    grant_scroll.set_child(Some(&grant_list));
    grant_body.append(&grant_scroll);
    let grant_buttons = GtkBox::new(Orientation::Horizontal, 8);
    let revoke_button = named_button("lan-grant-revoke", "撤销所选");
    let transfer_button = named_button("lan-grant-transfer", "转移所有权");
    grant_buttons.append(&revoke_button);
    grant_buttons.append(&transfer_button);
    grant_body.append(&grant_buttons);
    let grant_status = status_label("尚未加载授权。");
    grant_body.append(&grant_status);
    lower.append(&grant_panel);

    let (summary_panel, summary_body) = panel("只读摘要");
    let summary_view = TextView::new();
    summary_view.set_widget_name("lan-summary-view");
    summary_view.set_editable(false);
    summary_view.set_monospace(true);
    summary_view.set_wrap_mode(gtk::WrapMode::WordChar);
    let summary_scroll = ScrolledWindow::new();
    summary_scroll.set_min_content_height(150);
    summary_scroll.set_child(Some(&summary_view));
    summary_body.append(&summary_scroll);
    let summary_button = named_button("lan-summary-fetch", "查看所选授权摘要");
    summary_body.append(&summary_button);
    let summary_status = status_label("配对成功后自动读取一次；之后可手动刷新。");
    summary_body.append(&summary_status);
    lower.append(&summary_panel);

    let (audit_panel, audit_body) = panel("审计");
    let audit_list = ListBox::new();
    audit_list.set_widget_name("lan-audit-list");
    let audit_scroll = ScrolledWindow::new();
    audit_scroll.set_min_content_height(130);
    audit_scroll.set_child(Some(&audit_list));
    audit_body.append(&audit_scroll);
    let audit_buttons = GtkBox::new(Orientation::Horizontal, 8);
    let audit_refresh = named_button("lan-audit-refresh", "刷新");
    let page_refresh = named_button("lan-refresh", "刷新全部");
    audit_buttons.append(&audit_refresh);
    audit_buttons.append(&page_refresh);
    audit_body.append(&audit_buttons);
    let audit_status = status_label("审计只读，最多 200 条。");
    audit_body.append(&audit_status);
    parent.append(&audit_panel);

    let page_status = status_label("");
    page_status.set_widget_name("lan-status");
    parent.append(&page_status);

    let page = Rc::new(LanPage {
        state: state.clone(),
        device: RefCell::new(None),
        account: RefCell::new(None),
        peers: RefCell::new(Vec::new()),
        selected_peer: RefCell::new(None),
        grants: RefCell::new(Vec::new()),
        selected_grant: RefCell::new(None),
        projects,
        host: RefCell::new(None),
        device_entry,
        email_entry,
        display_entry,
        identity_status,
        host_status,
        host_port,
        device_save,
        account_save,
        account_clear,
        peer_list,
        peer_status,
        join_code,
        manual_host,
        manual_port,
        join_button,
        join_status,
        project_combo,
        ttl_spin,
        invite_button,
        invite_code,
        invite_status,
        grant_list,
        grant_status,
        revoke_button,
        transfer_button,
        summary_view,
        summary_status,
        summary_button,
        audit_list,
        audit_status,
        audit_refresh,
        page_refresh,
        page_status,
    });

    page.connect_events();

    // 发现线程尽早启动；身份未加载时只监听不广播。
    let _ = discovery::start();
    page.load_identity();
    page.refresh_grants();
    page.refresh_audit();
    page.tick();
    start_ticker(&page);
}

impl LanPage {
    fn connect_events(self: &Rc<Self>) {
        {
            let page = self.clone();
            self.device_save.connect_clicked(move |_| page.save_device());
        }
        {
            let page = self.clone();
            self.device_entry.connect_activate(move |_| page.save_device());
        }
        {
            let page = self.clone();
            self.account_save.connect_clicked(move |_| page.save_account());
        }
        {
            let page = self.clone();
            self.account_clear.connect_clicked(move |_| page.clear_account());
        }
        {
            let page = self.clone();
            self.join_button.connect_clicked(move |_| page.join_selected());
        }
        {
            let page = self.clone();
            self.invite_button.connect_clicked(move |_| page.create_invite());
        }
        {
            let page = self.clone();
            self.revoke_button.connect_clicked(move |_| page.revoke_selected());
        }
        {
            let page = self.clone();
            self.transfer_button.connect_clicked(move |_| page.transfer_selected());
        }
        {
            let page = self.clone();
            self.summary_button.connect_clicked(move |_| page.fetch_selected_summary());
        }
        {
            let page = self.clone();
            self.audit_refresh.connect_clicked(move |_| page.refresh_audit());
        }
        {
            let page = self.clone();
            self.page_refresh.connect_clicked(move |_| page.refresh_all());
        }
        {
            let page = self.clone();
            self.peer_list.connect_row_selected(move |_list, row| {
                let selected = row
                    .and_then(|row| page.peers.borrow().get(row.index().max(0) as usize).cloned());
                page.selected_peer.replace(selected);
            });
        }
        {
            let page = self.clone();
            self.grant_list.connect_row_selected(move |_list, row| {
                let selected = row
                    .and_then(|row| page.grants.borrow().get(row.index().max(0) as usize).cloned());
                page.selected_grant.replace(selected);
            });
        }
    }

    fn load_identity(self: &Rc<Self>) {
        match self.state.client.lan_identity() {
            Ok(identity) => self.apply_identity(identity),
            Err(error) => {
                self.identity_status.set_text(&format!(
                    "{}（协作记录需要 native core 0.14.0+）",
                    error.user_message()
                ));
                self.identity_status.add_css_class("library-status-error");
                self.page_status
                    .set_text("协作功能暂不可用：去掉 --fixture，并确认 core 版本 ≥ 0.14.0。");
            }
        }
    }

    fn apply_identity(self: &Rc<Self>, identity: LanIdentity) {
        let device = identity.device;
        let account = identity.account;
        self.device_entry.set_text(&device.name);
        if let Some(account) = &account {
            self.email_entry.set_text(&account.email);
            self.display_entry.set_text(&account.display_name);
        }
        self.identity_status.set_text(&format!(
            "设备 {} · {}",
            short_id(&device.device_id),
            if device.updated_at.is_empty() { "已加载" } else { "已同步" }
        ));
        self.identity_status.remove_css_class("library-status-error");
        self.device.replace(Some(device.clone()));
        self.account.replace(account.clone());

        let port = match host::start(self.state.clone(), &device.device_id, &device.name) {
            Ok(session) => {
                let port = session.port.get();
                self.host_status
                    .set_text(&format!("主机监听 0.0.0.0:{port} · 配对与摘要均为明文 HTTP"));
                self.host_status.remove_css_class("library-status-error");
                self.host_port.set_text(&format!("主机端口 {port}"));
                self.host.replace(Some(session));
                port
            }
            Err(error) => {
                self.host_status.set_text(&error);
                self.host_status.add_css_class("library-status-error");
                0
            }
        };
        let beacon_account = account.map(|account| proto::BeaconAccount {
            email: account.email,
            display_name: account.display_name,
        });
        discovery::update_local(LocalConfig {
            device_id: device.device_id,
            name: device.name,
            account: beacon_account,
            pair_port: port,
            project_count: self.projects.len() as u32,
        });
    }

    fn save_device(self: &Rc<Self>) {
        let name = self.device_entry.text().trim().to_string();
        if name.is_empty() || name.chars().count() > 60 {
            self.set_identity_error("设备名需要 1–60 个字符。");
            return;
        }
        match self.state.client.lan_save_identity(&name) {
            Ok(device) => {
                self.device_entry.set_text(&device.name);
                self.device.replace(Some(device.clone()));
                self.identity_status
                    .set_text(&format!("设备名已保存 · {}", short_id(&device.device_id)));
                self.identity_status.remove_css_class("library-status-error");
                self.push_beacon_config();
            }
            Err(error) => self.set_identity_error(&error.user_message()),
        }
    }

    fn save_account(self: &Rc<Self>) {
        let email = self.email_entry.text().trim().to_string();
        let display_name = self.display_entry.text().trim().to_string();
        if !proto::valid_email(&email) || email.chars().count() > 200 {
            self.set_identity_error("邮箱格式不合法（需要 name@example.com）。");
            return;
        }
        if display_name.chars().count() > 60 {
            self.set_identity_error("显示名最多 60 个字符。");
            return;
        }
        match self.state.client.lan_save_account(&email, &display_name) {
            Ok(account) => {
                self.account.replace(Some(account.clone()));
                self.identity_status
                    .set_text(&format!("账号已保存 · {}", account.email));
                self.identity_status.remove_css_class("library-status-error");
                self.push_beacon_config();
            }
            Err(error) => self.set_identity_error(&error.user_message()),
        }
    }

    fn clear_account(self: &Rc<Self>) {
        match self.state.client.lan_clear_account() {
            Ok(_) => {
                self.email_entry.set_text("");
                self.display_entry.set_text("");
                self.account.replace(None);
                self.identity_status.set_text("账号标签已清除。");
                self.identity_status.remove_css_class("library-status-error");
                self.push_beacon_config();
            }
            Err(error) => self.set_identity_error(&error.user_message()),
        }
    }

    fn push_beacon_config(self: &Rc<Self>) {
        let Some(device) = self.device.borrow().clone() else {
            return;
        };
        let account = self.account.borrow().clone().map(|account| proto::BeaconAccount {
            email: account.email,
            display_name: account.display_name,
        });
        let port = self
            .host
            .borrow()
            .as_ref()
            .map(|session| session.port.get())
            .unwrap_or(0);
        discovery::update_local(LocalConfig {
            device_id: device.device_id,
            name: device.name,
            account,
            pair_port: port,
            project_count: self.projects.len() as u32,
        });
    }

    fn set_identity_error(self: &Rc<Self>, message: &str) {
        self.identity_status.set_text(message);
        self.identity_status.add_css_class("library-status-error");
    }

    fn tick(self: &Rc<Self>) {
        self.refresh_peers();
        self.update_invite_countdown();
    }

    fn refresh_peers(self: &Rc<Self>) {
        let peers = discovery::snapshot();
        if *self.peers.borrow() == peers {
            return;
        }
        clear_list(&self.peer_list);
        for peer in &peers {
            self.peer_list.append(&peer_row(peer));
        }
        self.peers.replace(peers.clone());
        let error = discovery::error();
        self.peer_status.set_text(&match error.as_deref() {
            Some(error) => error.to_string(),
            None if peers.is_empty() => "UDP 47899 · 暂无邻居（3 秒广播 / 15 秒过期）".into(),
            None => format!("UDP 47899 · 发现 {} 台设备", peers.len()),
        });
        if error.is_some() {
            self.peer_status.add_css_class("library-status-error");
        } else {
            self.peer_status.remove_css_class("library-status-error");
        }
    }

    fn selected_project(self: &Rc<Self>) -> Option<ProjectSummary> {
        let index = self.project_combo.selected() as usize;
        self.projects.get(index).cloned()
    }

    fn create_invite(self: &Rc<Self>) {
        let Some(project) = self.selected_project() else {
            self.invite_status.set_text("先在下方选择课题。");
            return;
        };
        let ttl = self.ttl_spin.value_as_int().clamp(5, 1440) as u32;
        match self
            .state
            .client
            .lan_create_invite(&project.id, LAN_ROLE_PARTICIPANT, Some(ttl))
        {
            Ok(invite) => {
                self.invite_code.set_text(&invite.code);
                let expires_at = format::parse_iso8601(&invite.expires_at)
                    .unwrap_or_else(|| proto::unix_now() + ttl as i64 * 60);
                if let Some(session) = self.host.borrow().as_ref() {
                    session.invites.borrow_mut().push(host::HostInvite {
                        invite_id: invite.invite_id.clone(),
                        code: invite.code.clone(),
                        expires_at,
                    });
                }
                self.invite_status.set_text(&format!(
                    "邀请已创建 · {} · 有效期 {} 分钟（只显示这一次）",
                    project.title, ttl
                ));
                self.invite_status.remove_css_class("library-status-error");
            }
            Err(error) => {
                self.invite_status.set_text(&error.user_message());
                self.invite_status.add_css_class("library-status-error");
            }
        }
    }

    fn update_invite_countdown(self: &Rc<Self>) {
        let Some(session) = self.host.borrow().clone() else {
            return;
        };
        let invites = session.invites.borrow();
        let now = proto::unix_now();
        if let Some(invite) = invites.iter().find(|invite| invite.expires_at > now) {
            self.invite_status.set_text(&format!(
                "邀请 {} · {}",
                invite.code,
                invite_countdown_label(invite.expires_at, now)
            ));
        } else if !invites.is_empty() {
            self.invite_status.set_text("最近的邀请已过期，请重新创建。");
        }
    }

    fn join_selected(self: &Rc<Self>) {
        let code = proto::normalize_invite_code(&self.join_code.text());
        if !proto::is_invite_code(&code) {
            self.join_status.set_text("邀请码需要 8 位（不含 I/O/0/1）。");
            self.join_status.add_css_class("library-status-error");
            return;
        }
        let manual_host = self.manual_host.text().trim().to_string();
        let endpoint = if manual_host.is_empty() {
            self.selected_peer
                .borrow()
                .clone()
                .map(|peer| (peer.address.clone(), peer.pair_port))
        } else {
            match self.manual_port.text().trim().parse::<u16>() {
                Ok(port) if port > 0 => Some((manual_host.clone(), port)),
                _ => {
                    self.join_status.set_text("直连时需要一个 1–65535 的端口。");
                    self.join_status.add_css_class("library-status-error");
                    return;
                }
            }
        };
        let Some((host_address, port)) = endpoint else {
            self.join_status.set_text("先选中一台发现到的设备，或填写直连地址与端口。");
            self.join_status.add_css_class("library-status-error");
            return;
        };
        let Some(device) = self.device.borrow().clone() else {
            self.join_status.set_text("设备身份尚未加载。");
            self.join_status.add_css_class("library-status-error");
            return;
        };
        let account = self.account.borrow().clone().map(|account| proto::PairAccount {
            email: account.email,
            display_name: account.display_name,
        });
        let request = proto::PairRequest {
            code: code.clone(),
            device: proto::PairDevice {
                device_id: device.device_id.clone(),
                name: device.name.clone(),
            },
            account,
        };
        self.join_status.set_text("正在配对…");
        self.join_status.remove_css_class("library-status-error");
        let (sender, receiver) = std::sync::mpsc::channel();
        let request_address = host_address.clone();
        std::thread::spawn(move || {
            let result = proto::http_pair(&request_address, port, &request, proto::HTTP_TIMEOUT);
            let _ = sender.send(result);
        });
        let page = self.clone();
        let peer_email = self.account.borrow().as_ref().map(|account| account.email.clone());
        poll_result(receiver, move |result| match result {
            Ok(response) => {
                if let Err(error) = proto::save_secret(
                    &page.state.data_dir,
                    &response.grant_id,
                    &response.secret,
                ) {
                    page.join_status
                        .set_text(&format!("配对成功但密钥落盘失败：{error}"));
                    page.join_status.add_css_class("library-status-error");
                    return;
                }
                let _ = proto::save_endpoint(
                    &page.state.data_dir,
                    &response.grant_id,
                    &proto::PeerEndpoint {
                        host: host_address.clone(),
                        port,
                    },
                );
                let grant = LanImportGrant {
                    grant_id: response.grant_id.clone(),
                    project_id: response.project_id.clone(),
                    role: if response.role.is_empty() {
                        LAN_ROLE_PARTICIPANT.to_string()
                    } else {
                        response.role.clone()
                    },
                    host_device_id: response.host_device.device_id.clone(),
                    host_name: response.host_device.name.clone(),
                    peer_email: peer_email.clone(),
                };
                match page.state.client.lan_import_grant(
                    &response.project_id,
                    &response.project_title,
                    &grant,
                ) {
                    Ok(_) => {
                        page.join_status
                            .set_text(&format!("已加入「{}」。", response.project_title));
                        page.join_status.remove_css_class("library-status-error");
                        page.refresh_grants();
                        page.begin_summary(&response.grant_id, &response.project_id);
                    }
                    Err(error) => {
                        page.join_status.set_text(&format!(
                            "配对成功，但本地授权写入失败：{}",
                            error.user_message()
                        ));
                        page.join_status.add_css_class("library-status-error");
                    }
                }
            }
            Err(error) => {
                page.join_status.set_text(&error);
                page.join_status.add_css_class("library-status-error");
            }
        });
    }

    fn refresh_grants(self: &Rc<Self>) {
        match self.state.client.lan_grants(None) {
            Ok(grants) => {
                clear_list(&self.grant_list);
                for grant in &grants {
                    self.grant_list.append(&grant_row(grant));
                }
                self.grants.replace(grants.clone());
                self.grant_status.set_text(&format!("{} 条授权", grants.len()));
                self.grant_status.remove_css_class("library-status-error");
            }
            Err(error) => {
                self.grant_status.set_text(&error.user_message());
                self.grant_status.add_css_class("library-status-error");
            }
        }
    }

    fn revoke_selected(self: &Rc<Self>) {
        let Some(grant) = self.selected_grant.borrow().clone() else {
            self.grant_status.set_text("先选中一条授权。");
            return;
        };
        match self
            .state
            .client
            .lan_revoke_grant(&grant.project_id, &grant.grant_id)
        {
            Ok(revoked) => {
                self.grant_status.set_text(if revoked.is_revoked() {
                    "授权已撤销。"
                } else {
                    "撤销请求已提交。"
                });
                self.grant_status.remove_css_class("library-status-error");
                // 访客端撤销后清掉本机密钥与对端地址；主机端本来就没有这两个文件。
                proto::delete_grant_files(&self.state.data_dir, &revoked.grant_id);
                self.refresh_grants();
            }
            Err(error) => {
                self.grant_status.set_text(&error.user_message());
                self.grant_status.add_css_class("library-status-error");
            }
        }
    }

    fn transfer_selected(self: &Rc<Self>) {
        let Some(grant) = self.selected_grant.borrow().clone() else {
            self.grant_status.set_text("先选中一条授权。");
            return;
        };
        let Some(device) = self.device.borrow().clone() else {
            self.grant_status.set_text("设备身份尚未加载。");
            return;
        };
        if grant.role == LAN_ROLE_OWNER {
            self.grant_status.set_text("不能把所有权转移给当前所有者。");
            return;
        }
        match self.state.client.lan_transfer_ownership(
            &grant.project_id,
            &grant.grant_id,
            &device.device_id,
        ) {
            Ok(result) => {
                self.grant_status.set_text(&format!(
                    "所有权已转移：{} → {}",
                    short_id(&result.previous_owner_grant_id),
                    short_id(&result.owner_grant_id)
                ));
                self.refresh_grants();
            }
            Err(error) => {
                self.grant_status.set_text(&error.user_message());
                self.grant_status.add_css_class("library-status-error");
            }
        }
    }

    fn fetch_selected_summary(self: &Rc<Self>) {
        let Some(grant) = self.selected_grant.borrow().clone() else {
            self.summary_status.set_text("先选中一条访客授权。");
            return;
        };
        self.begin_summary(&grant.grant_id, &grant.project_id);
    }

    fn begin_summary(self: &Rc<Self>, grant_id: &str, project_id: &str) {
        let endpoint = proto::load_endpoint(&self.state.data_dir, grant_id);
        let secret = proto::load_secret(&self.state.data_dir, grant_id);
        let (Ok(Some(endpoint)), Ok(Some(secret))) = (endpoint, secret) else {
            self.summary_status
                .set_text("本机没有这条授权的对端地址或密钥（主机端授权无法从本机取摘要）。");
            return;
        };
        self.summary_status.set_text("正在读取签名摘要…");
        self.summary_status.remove_css_class("library-status-error");
        let grant_id = grant_id.to_string();
        let project_id = project_id.to_string();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = proto::http_fetch_summary(
                &endpoint.host,
                endpoint.port,
                &secret,
                &grant_id,
                &project_id,
                proto::HTTP_TIMEOUT,
            );
            let _ = sender.send(result);
        });
        let page = self.clone();
        poll_result(receiver, move |result| match result {
            Ok(summary) => {
                let text = host::summary_document(&summary);
                page.summary_view.buffer().set_text(&text);
                page.summary_status.set_text(&format!(
                    "{} · 只读摘要 · 更新于 {}",
                    summary.project.title,
                    format::updated_label(&summary.project.updated_at)
                ));
                page.summary_status.remove_css_class("library-status-error");
            }
            Err(error) => {
                page.summary_status.set_text(&error);
                page.summary_status.add_css_class("library-status-error");
            }
        });
    }

    fn refresh_audit(self: &Rc<Self>) {
        match self
            .state
            .client
            .lan_audit(None, Some(LAN_AUDIT_DEFAULT_LIMIT.min(LAN_AUDIT_MAX_LIMIT)))
        {
            Ok(events) => {
                clear_list(&self.audit_list);
                for event in &events {
                    self.audit_list.append(&audit_row(event));
                }
                self.audit_status
                    .set_text(&format!("{} 条协作事件", events.len()));
                self.audit_status.remove_css_class("library-status-error");
            }
            Err(error) => {
                self.audit_status.set_text(&error.user_message());
                self.audit_status.add_css_class("library-status-error");
            }
        }
    }

    fn refresh_all(self: &Rc<Self>) {
        self.load_identity();
        self.refresh_grants();
        self.refresh_audit();
        self.refresh_peers();
        self.page_status.set_text("已刷新身份、授权与审计。");
    }
}

fn start_ticker(page: &Rc<LanPage>) {
    let weak = Rc::downgrade(page);
    glib::timeout_add_seconds_local(1, move || {
        if let Some(page) = weak.upgrade() {
            page.tick();
        }
        glib::ControlFlow::Continue
    });
}

fn poll_result<T: 'static>(
    receiver: std::sync::mpsc::Receiver<Result<T, String>>,
    done: impl FnOnce(Result<T, String>) + 'static,
) {
    let done = Rc::new(RefCell::new(Some(done)));
    glib::timeout_add_local(Duration::from_millis(80), move || {
        match receiver.try_recv() {
            Ok(result) => {
                if let Some(done) = done.borrow_mut().take() {
                    done(result);
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                if let Some(done) = done.borrow_mut().take() {
                    done(Err("协作请求线程意外结束，请重试。".into()));
                }
                glib::ControlFlow::Break
            }
        }
    });
}

fn panel(title: &str) -> (GtkBox, GtkBox) {
    let outer = GtkBox::new(Orientation::Vertical, 8);
    outer.add_css_class("panel");
    outer.set_hexpand(true);
    let heading = Label::new(Some(title));
    heading.add_css_class("card-title");
    heading.set_halign(gtk::Align::Start);
    outer.append(&heading);
    let body = GtkBox::new(Orientation::Vertical, 8);
    outer.append(&body);
    (outer, body)
}

fn named_button(name: &str, label: &str) -> Button {
    let button = Button::with_label(label);
    button.set_widget_name(name);
    button
}

fn entry(name: &str, placeholder: &str) -> Entry {
    let entry = Entry::new();
    entry.set_widget_name(name);
    entry.set_placeholder_text(Some(placeholder));
    entry
}

fn field_row(label: &str, widget: &impl IsA<gtk::Widget>, button: Option<&Button>) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let key = Label::new(Some(label));
    key.set_width_chars(8);
    key.set_xalign(0.0);
    row.append(&key);
    row.append(widget);
    widget.set_hexpand(true);
    if let Some(button) = button {
        row.append(button);
    }
    row
}

fn status_label(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("muted");
    label.set_wrap(true);
    label.set_xalign(0.0);
    label
}

fn peer_row(peer: &PeerView) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("lan-peer-{}", short_id(&peer.device_id)));
    let body = GtkBox::new(Orientation::Vertical, 2);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(8);
    body.set_margin_end(8);
    let name = Label::new(Some(&format!("{} · {} 个课题", peer.name, peer.project_count)));
    name.set_xalign(0.0);
    body.append(&name);
    let account = peer
        .account_email
        .clone()
        .or_else(|| peer.account_display.clone())
        .unwrap_or_else(|| "未绑定账号".into());
    let detail = Label::new(Some(&format!(
        "{} · {}:{} · {}",
        account, peer.address, peer.pair_port, peer.version
    )));
    detail.add_css_class("muted");
    detail.set_xalign(0.0);
    body.append(&detail);
    row.set_child(Some(&body));
    row
}

fn grant_row(grant: &LanGrant) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("lan-grant-{}", short_id(&grant.grant_id)));
    let body = GtkBox::new(Orientation::Vertical, 2);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(8);
    body.set_margin_end(8);
    let badge = if grant.is_owner() {
        role_label(LAN_ROLE_OWNER)
    } else {
        role_label(&grant.role)
    };
    let title = Label::new(Some(&format!("{badge} · {}", grant.device_name)));
    title.set_xalign(0.0);
    body.append(&title);
    let account = grant.account_email.clone().unwrap_or_else(|| "未绑定账号".into());
    let detail = Label::new(Some(&format!(
        "{} · {} · {}",
        grant.project_title,
        account,
        format::updated_label(if grant.is_revoked() {
            grant.revoked_at.as_deref().unwrap_or("")
        } else {
            grant.last_seen_at.as_deref().unwrap_or(&grant.created_at)
        })
    )));
    detail.add_css_class("muted");
    detail.set_xalign(0.0);
    body.append(&detail);
    row.set_child(Some(&body));
    row.set_height_request(56);
    row
}

fn audit_row(event: &crate::backend::LanAuditEvent) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let body = GtkBox::new(Orientation::Vertical, 2);
    body.set_margin_top(4);
    body.set_margin_bottom(4);
    body.set_margin_start(8);
    body.set_margin_end(8);
    let title = Label::new(Some(&format!("{} · {}", event.label(), event.project_id)));
    title.set_xalign(0.0);
    body.append(&title);
    let detail = Label::new(Some(&format!(
        "{} · {} · {}",
        format::updated_label(&event.at),
        short_id(&event.device_id),
        event.detail_text()
    )));
    detail.add_css_class("muted");
    detail.set_xalign(0.0);
    body.append(&detail);
    row.set_child(Some(&body));
    row
}

fn clear_list(list: &ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn short_id(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        "—".into()
    } else if trimmed.chars().count() > 10 {
        trimmed.chars().take(10).collect()
    } else {
        trimmed.to_string()
    }
}

fn role_label(role: &str) -> &'static str {
    match role {
        LAN_ROLE_OWNER => "所有者",
        LAN_ROLE_PARTICIPANT => "参与者",
        _ => "未知角色",
    }
}

fn invite_countdown_label(expires_at: i64, now: i64) -> String {
    let remaining = (expires_at - now).max(0);
    if remaining == 0 {
        "已过期".into()
    } else {
        format!("剩余 {:02}:{:02}", remaining / 60, remaining % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_countdown_clamps_and_formats() {
        assert_eq!(invite_countdown_label(1_700, 1_000), "剩余 11:40");
        assert_eq!(invite_countdown_label(1_000, 2_000), "已过期");
    }

    #[test]
    fn role_labels_cover_contract_roles() {
        assert_eq!(role_label("owner"), "所有者");
        assert_eq!(role_label("participant"), "参与者");
        assert_eq!(role_label("guest"), "未知角色");
    }

    #[test]
    fn short_id_keeps_prefix() {
        assert_eq!(short_id(""), "—");
        assert_eq!(short_id("abc"), "abc");
        assert_eq!(short_id("0123456789abcdef"), "0123456789");
    }
}
