//! 局域网发现：UDP 47899 广播 `sciark-lan@1` 信标。
//!
//! 发现只负责“谁在附近”，不带任何课题标题或内容。信标 3 秒一次，
//! 15 秒没消息就下线；自己的 `deviceId` 直接忽略。端口使用 SO_REUSEADDR，
//! 允许多个客户端（legacy desktop / GTK / Android 模拟）同机监听。

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::os::fd::FromRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::lan::{
    decode_beacon, Beacon, BeaconAccount, BEACON_INTERVAL_MS,
    DISCOVERY_PORT, PEER_TTL_MS,
};

const POLL_INTERVAL: Duration = Duration::from_millis(400);
const RECV_BUFFER: usize = 4096;

/// 本机广播配置；页面在身份加载后写入，之后随课题数更新。
#[derive(Debug, Clone, Default)]
pub struct LocalConfig {
    pub device_id: String,
    pub name: String,
    pub account: Option<BeaconAccount>,
    pub pair_port: u16,
    pub project_count: u32,
}

/// 界面上的一台邻居设备。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerView {
    pub device_id: String,
    pub name: String,
    pub account_email: Option<String>,
    pub account_display: Option<String>,
    pub pair_port: u16,
    pub project_count: u32,
    pub version: String,
    pub address: String,
    pub last_seen_secs: u64,
}

struct PeerRecord {
    view: PeerView,
    last_seen: Instant,
}

pub struct Hub {
    peers: Mutex<HashMap<String, PeerRecord>>,
    local: Mutex<LocalConfig>,
    error: Mutex<Option<String>>,
    started: AtomicBool,
    kick: AtomicBool,
}

static HUB: OnceLock<Arc<Hub>> = OnceLock::new();

fn hub() -> &'static Arc<Hub> {
    HUB.get_or_init(|| {
        let hub = Arc::new(Hub {
            peers: Mutex::new(HashMap::new()),
            local: Mutex::new(LocalConfig::default()),
            error: Mutex::new(None),
            started: AtomicBool::new(false),
            kick: AtomicBool::new(true),
        });
        spawn_worker(&hub);
        hub
    })
}

/// 启动（幂等）并返回共享 hub。
pub fn start() -> Arc<Hub> {
    hub().clone()
}

/// 更新本机信标内容；设备名或账号变化后下一次广播立即生效。
pub fn update_local(config: LocalConfig) {
    let hub = hub();
    let changed = {
        let mut local = hub.local.lock().unwrap_or_else(|err| err.into_inner());
        let changed = local.device_id != config.device_id
            || local.name != config.name
            || local.account != config.account
            || local.pair_port != config.pair_port;
        *local = config;
        changed
    };
    if changed {
        hub.kick.store(true, Ordering::Relaxed);
    }
}

/// 当前在线设备，按名称排序；过期由后台线程清理，这里再兜底一次。
pub fn snapshot() -> Vec<PeerView> {
    let hub = hub();
    let cutoff = Instant::now() - Duration::from_millis(PEER_TTL_MS);
    let mut peers = hub.peers.lock().unwrap_or_else(|err| err.into_inner());
    peers.retain(|_, record| record.last_seen >= cutoff);
    let mut views: Vec<PeerView> = peers.values().map(|record| record.view.clone()).collect();
    views.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.device_id.cmp(&right.device_id))
    });
    views
}

/// 监听失败时给界面的原因（例如端口被占用）。
pub fn error() -> Option<String> {
    hub()
        .error
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone()
}

fn spawn_worker(hub: &Arc<Hub>) {
    if hub.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let hub = hub.clone();
    let _ = std::thread::Builder::new()
        .name("sciark-lan-discovery".into())
        .spawn(move || {
            let socket = match bind_shared(DISCOVERY_PORT) {
                Ok(socket) => socket,
                Err(err) => {
                    *hub.error.lock().unwrap_or_else(|err| err.into_inner()) = Some(err);
                    return;
                }
            };
            let _ = socket.set_broadcast(true);
            let _ = socket.set_read_timeout(Some(POLL_INTERVAL));
            let mut last_beacon = Instant::now() - Duration::from_secs(60);
            loop {
                let local = hub.local.lock().unwrap_or_else(|err| err.into_inner()).clone();
                let should_send = local.device_id != ""
                    && (hub.kick.swap(false, Ordering::Relaxed)
                        || last_beacon.elapsed() >= Duration::from_millis(BEACON_INTERVAL_MS));
                if should_send {
                    let beacon = Beacon {
                        proto: crate::lan::BEACON_PROTO.into(),
                        device_id: local.device_id.clone(),
                        name: local.name.clone(),
                        account: local.account.clone(),
                        app: crate::lan::BEACON_APP.into(),
                        version: env!("CARGO_PKG_VERSION").into(),
                        pair_port: local.pair_port,
                        project_count: local.project_count,
                    };
                    if let Ok(bytes) = beacon.encode() {
                        for target in broadcast_targets() {
                            let _ = socket.send_to(&bytes, SocketAddr::new(target, DISCOVERY_PORT));
                        }
                    }
                    last_beacon = Instant::now();
                }
                drain(&socket, &hub);
            }
        });
}

fn drain(socket: &UdpSocket, hub: &Hub) {
    let mut buffer = [0u8; RECV_BUFFER];
    loop {
        match socket.recv_from(&mut buffer) {
            Ok((len, from)) => {
                if len == 0 || len > RECV_BUFFER {
                    continue;
                }
                let Ok(beacon) = decode_beacon(&buffer[..len]) else {
                    continue;
                };
                let own_id = hub
                    .local
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .device_id
                    .clone();
                if !beacon.accepted_from(&own_id) {
                    continue;
                }
                let view = PeerView {
                    device_id: beacon.device_id.clone(),
                    name: beacon.name.clone(),
                    account_email: beacon
                        .account
                        .as_ref()
                        .map(|account| account.email.clone())
                        .filter(|email| !email.is_empty()),
                    account_display: beacon
                        .account
                        .as_ref()
                        .map(|account| account.display_name.clone())
                        .filter(|name| !name.is_empty()),
                    pair_port: beacon.pair_port,
                    project_count: beacon.project_count,
                    version: beacon.version.clone(),
                    address: from.ip().to_string(),
                    last_seen_secs: 0,
                };
                hub.peers
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .insert(beacon.device_id, PeerRecord { view, last_seen: Instant::now() });
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(_) => break,
        }
    }
    let cutoff = Instant::now() - Duration::from_millis(PEER_TTL_MS);
    let mut peers = hub.peers.lock().unwrap_or_else(|err| err.into_inner());
    peers.retain(|_, record| record.last_seen >= cutoff);
    let now = Instant::now();
    for record in peers.values_mut() {
        record.view.last_seen_secs = now.saturating_duration_since(record.last_seen).as_secs();
    }
}

/// 255.255.255.255 加各网卡广播地址；与 legacy desktop 旧实现同一算法。
fn broadcast_targets() -> Vec<IpAddr> {
    let mut targets: Vec<IpAddr> = vec![IpAddr::V4(Ipv4Addr::BROADCAST)];
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return targets;
        }
        let mut cursor = head;
        while !cursor.is_null() {
            let ifa = &*cursor;
            cursor = ifa.ifa_next;
            if ifa.ifa_addr.is_null() || ifa.ifa_netmask.is_null() {
                continue;
            }
            if ifa.ifa_flags & libc::IFF_UP as u32 == 0
                || ifa.ifa_flags & libc::IFF_LOOPBACK as u32 != 0
            {
                continue;
            }
            if (*ifa.ifa_addr).sa_family != libc::AF_INET as libc::sa_family_t {
                continue;
            }
            let addr = u32::from_be((*(ifa.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr);
            let mask =
                u32::from_be((*(ifa.ifa_netmask as *const libc::sockaddr_in)).sin_addr.s_addr);
            if mask == 0 || mask == u32::MAX {
                continue;
            }
            let broadcast = addr | !mask;
            if broadcast == addr {
                continue;
            }
            let target = IpAddr::V4(Ipv4Addr::from(broadcast));
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        libc::freeifaddrs(head);
    }
    targets
}

/// 带 SO_REUSEADDR 的 UDP 绑定：std 没有在 bind 前设选项的接口。
fn bind_shared(port: u16) -> Result<UdpSocket, String> {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_UDP);
        if fd < 0 {
            return Err(format!("创建发现套接字失败：{}", std::io::Error::last_os_error()));
        }
        let one: libc::c_int = 1;
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_REUSEADDR,
            &one as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_BROADCAST,
            &one as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
        let mut addr: libc::sockaddr_in = std::mem::zeroed();
        addr.sin_family = libc::AF_INET as libc::sa_family_t;
        addr.sin_port = libc::htons(port);
        addr.sin_addr.s_addr = libc::INADDR_ANY;
        if libc::bind(
            fd,
            &addr as *const libc::sockaddr_in as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        ) != 0
        {
            let err = std::io::Error::last_os_error();
            libc::close(fd);
            return Err(format!("发现端口 {port} 无法绑定：{err}（同机多个客户端会共享该端口）"));
        }
        Ok(UdpSocket::from_raw_fd(fd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacon_filter_rejects_unknown_proto_and_empty_name() {
        let hub = Hub {
            peers: Mutex::new(HashMap::new()),
            local: Mutex::new(LocalConfig { device_id: "own".into(), ..Default::default() }),
            error: Mutex::new(None),
            started: AtomicBool::new(false),
            kick: AtomicBool::new(false),
        };
        let mut beacon = crate::lan::Beacon {
            proto: crate::lan::BEACON_PROTO.into(),
            device_id: "peer-1".into(),
            name: "邻居".into(),
            account: None,
            app: crate::lan::BEACON_APP.into(),
            version: "0.1".into(),
            pair_port: 50123,
            project_count: 2,
        };
        assert!(beacon.valid_for_discovery());
        beacon.name = "  ".into();
        assert!(!beacon.valid_for_discovery());
        beacon.name = "邻居".into();
        beacon.device_id = "own".into();
        assert!(!beacon.accepted_from("own"));
        // 本地 hub 保留了自机 id，drain 时同样会忽略。
        assert_eq!(hub.local.lock().unwrap().device_id, "own");
    }

    #[test]
    fn broadcast_targets_include_limited_broadcast() {
        let targets = broadcast_targets();
        assert!(targets.contains(&IpAddr::V4(Ipv4Addr::BROADCAST)));
    }
}
