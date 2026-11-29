//! 智研方舟 SciArk — Linux 原生客户端（GTK 4 / gtk4-rs）。
//!
//! 只做桌面外壳：课题列表、新建课题表单、工作区窗口。所有数据读写都发给
//! native core 契约（`protocol/native-core-v1.md`），本地不做业务判断。

mod app;
mod backend;
mod format;
mod lan;
mod theme;

fn main() -> gtk::glib::ExitCode {
    app::run(app::Options::from_env())
}
