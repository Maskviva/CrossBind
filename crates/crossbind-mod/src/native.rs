//! 纯 Rust 原生协商与入站包改写层（基于 Pier `native_detour` API）。
//!
//! 仅安装两个底层钩子：
//! 1. `NetworkSystem::onNewIncomingConnection`：在 BDS 包装 `NetworkPeer` 装饰器链之前记录底层裸指针与 `conn_id`；
//! 2. `BatchedNetworkPeer::_receivePacket`：沿 `NetworkPeer::mPeer`（偏移 +8）追溯 `conn_id`，
//!    在 BDS 解码前完成握手协议号改写及后续所有 Serverbound 协议包的原地改写/丢弃。

use crate::logfile::FileLogger;
use crate::peers::Peers;
use crate::properties::{Config, Network};
use crate::routes::PIER_SERVER;
use bedrock_translator::{packet_ids::ids, Direction, Outcome, Registry};
use levilamina::integrations::native::{
    self as pier_native, NativeHook, PRIORITY_HIGH, PRIORITY_NORMAL,
};
use levilamina::{Logger, ModContext};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem;
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

const DATA_STATUS_HAS_DATA: i32 = 0;
const MSVC_SSO_CAP: usize = 15;
// `NetworkPeer::mPeer` is `std::shared_ptr<NetworkPeer>` at byte offset 8
// (immediately after the 8-byte vtable pointer). Its first word is `_Ptr`.
const NETWORK_PEER_MPEER_PTR_OFFSET: usize = 8;
const MAX_PEER_CHAIN_HOPS: usize = 8;

// MSVC x64 mangled symbols (BDS 1.26.60.x, /MD Release).
const SYM_RECEIVE_PACKET: &[&str] = &[
    "?_receivePacket@BatchedNetworkPeer@@UEAA?AW4DataStatus@NetworkPeer@@AEAV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AEBV?$shared_ptr@V?$time_point@Usteady_clock@chrono@std@@V?$duration@_JU?$ratio@$00$0DLJKMKAA@@std@@@23@@chrono@std@@@5@@Z",
    "?_receivePacket@BatchedNetworkPeer@@EEAA?AW4DataStatus@NetworkPeer@@AEAV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AEBV?$shared_ptr@V?$time_point@Usteady_clock@chrono@std@@V?$duration@_JU?$ratio@$00$0DLJKMKAA@@std@@@23@@chrono@std@@@5@@Z",
    "?_receivePacket@BatchedNetworkPeer@@MEAA?AW4DataStatus@NetworkPeer@@AEAV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AEBV?$shared_ptr@V?$time_point@Usteady_clock@chrono@std@@V?$duration@_JU?$ratio@$00$0DLJKMKAA@@std@@@23@@chrono@std@@@5@@Z",
    "?receivePacket@BatchedNetworkPeer@@UEAA?AW4DataStatus@NetworkPeer@@AEAV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AEBV?$shared_ptr@V?$time_point@Usteady_clock@chrono@std@@V?$duration@_JU?$ratio@$00$0DLJKMKAA@@std@@@23@@chrono@std@@@5@@Z",
];

const SYM_ON_NEW_INCOMING: &[&str] = &[
    "?onNewIncomingConnection@NetworkSystem@@UEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@VWebKey@@@4@@Z",
    "?onNewIncomingConnection@NetworkSystem@@UEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@UWebKey@@@4@@Z",
    "?onNewIncomingConnection@NetworkSystem@@EEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@VWebKey@@@4@@Z",
    "?onNewIncomingConnection@NetworkSystem@@EEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@UWebKey@@@4@@Z",
    "?onNewIncomingConnection@NetworkSystem@@MEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@VWebKey@@@4@@Z",
    "?onNewIncomingConnection@NetworkSystem@@MEAA_NAEBVNetworkIdentifier@@$$QEAV?$shared_ptr@VNetworkPeer@@@std@@V?$optional@UWebKey@@@4@@Z",
];

const SYM_NET_ID_GET_HASH: &[&str] = &["?getHash@NetworkIdentifier@@QEBA_KXZ"];

const SYM_STD_STRING_ASSIGN: &[&str] = &[
    "?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QEAAAEAV12@QEBD_K@Z",
    "?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QEAAAEAV12@PEBD_K@Z",
];

const SYM_STD_STRING_RESIZE: &[&str] =
    &["?resize@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QEAAX_K@Z"];

type ReceivePacketFn =
    unsafe extern "system" fn(*mut c_void, *mut MsvcString, *const c_void) -> i32;
type OnNewIncomingFn =
    unsafe extern "system" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> bool;
type GetHashFn = unsafe extern "system" fn(*const c_void) -> u64;
type StringAssignFn =
    unsafe extern "system" fn(*mut MsvcString, *const u8, usize) -> *mut MsvcString;
type StringResizeFn = unsafe extern "system" fn(*mut MsvcString, usize);

#[repr(C)]
union MsvcStringBuf {
    inline_buf: [u8; 16],
    heap_ptr: *mut u8,
}

/// MSVC x64 `/MD` Release `std::string` layout (32 bytes, `_ITERATOR_DEBUG_LEVEL == 0`).
#[repr(C)]
struct MsvcString {
    buf: MsvcStringBuf,
    size: usize,
    cap: usize,
}

impl MsvcString {
    #[inline]
    fn is_heap(&self) -> bool {
        self.cap > MSVC_SSO_CAP
    }

    #[inline]
    unsafe fn data_ptr(&self) -> *const u8 {
        if self.is_heap() {
            self.buf.heap_ptr as *const u8
        } else {
            self.buf.inline_buf.as_ptr()
        }
    }

    #[inline]
    unsafe fn data_mut(&mut self) -> *mut u8 {
        if self.is_heap() {
            self.buf.heap_ptr
        } else {
            self.buf.inline_buf.as_mut_ptr()
        }
    }

    #[inline]
    unsafe fn as_slice(&self) -> &[u8] {
        if self.size == 0 {
            return &[];
        }
        let ptr = self.data_ptr();
        if ptr.is_null() {
            return &[];
        }
        slice::from_raw_parts(ptr, self.size)
    }

    #[inline]
    unsafe fn as_mut_slice(&mut self) -> &mut [u8] {
        if self.size == 0 {
            return &mut [];
        }
        let ptr = self.data_mut();
        if ptr.is_null() {
            return &mut [];
        }
        slice::from_raw_parts_mut(ptr, self.size)
    }

    #[inline]
    unsafe fn clear(&mut self) {
        self.size = 0;
        let ptr = self.data_mut();
        if !ptr.is_null() {
            *ptr = 0;
        }
    }

    /// Replaces the payload bytes after `header_len`.
    /// Shrinks/same-capacity writes happen in-place with zero allocation;
    /// growth delegates to BDS's own `std::string::assign` / `resize` so BDS's allocator is used.
    unsafe fn replace_body(&mut self, header_len: usize, new_body: &[u8]) -> bool {
        let Some(new_len) = header_len.checked_add(new_body.len()) else {
            return false;
        };
        if new_len <= self.cap {
            let ptr = self.data_mut();
            if ptr.is_null() {
                return false;
            }
            if !new_body.is_empty() {
                ptr::copy_nonoverlapping(new_body.as_ptr(), ptr.add(header_len), new_body.len());
            }
            *ptr.add(new_len) = 0;
            self.size = new_len;
            return true;
        }

        let mut full = Vec::with_capacity(new_len);
        let cur = self.as_slice();
        if header_len > cur.len() {
            return false;
        }
        full.extend_from_slice(&cur[..header_len]);
        full.extend_from_slice(new_body);

        let assign_ptr = FN_STRING_ASSIGN.load(Ordering::Acquire);
        if !assign_ptr.is_null() {
            let assign: StringAssignFn = mem::transmute(assign_ptr);
            assign(self as *mut MsvcString, full.as_ptr(), full.len());
            return true;
        }

        let resize_ptr = FN_STRING_RESIZE.load(Ordering::Acquire);
        if !resize_ptr.is_null() {
            let resize: StringResizeFn = mem::transmute(resize_ptr);
            resize(self as *mut MsvcString, full.len());
            let dst = self.data_mut();
            if !dst.is_null() && self.size >= full.len() {
                ptr::copy_nonoverlapping(full.as_ptr(), dst, full.len());
                return true;
            }
        }

        false
    }
}

struct Context {
    peers: Arc<Peers>,
    registry: Arc<Registry>,
    logger: Logger,
    file_log: Arc<FileLogger>,
}

static ACTIVE_CTX: OnceLock<RwLock<Option<Arc<Context>>>> = OnceLock::new();
static RAW_PEER_TO_CONN: OnceLock<RwLock<HashMap<usize, u64>>> = OnceLock::new();
static BATCHED_PEER_TO_CONN: OnceLock<RwLock<HashMap<usize, u64>>> = OnceLock::new();

static ORIG_RECEIVE_PACKET: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIG_ON_NEW_INCOMING: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static FN_GET_HASH: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static FN_STRING_ASSIGN: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static FN_STRING_RESIZE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static WARNED_NO_GROW: AtomicBool = AtomicBool::new(false);

fn active_ctx() -> &'static RwLock<Option<Arc<Context>>> {
    ACTIVE_CTX.get_or_init(|| RwLock::new(None))
}

fn raw_peer_map() -> &'static RwLock<HashMap<usize, u64>> {
    RAW_PEER_TO_CONN.get_or_init(|| RwLock::new(HashMap::new()))
}

fn batched_peer_map() -> &'static RwLock<HashMap<usize, u64>> {
    BATCHED_PEER_TO_CONN.get_or_init(|| RwLock::new(HashMap::new()))
}

fn current_context() -> Option<Arc<Context>> {
    active_ctx().read().ok()?.clone()
}

/// Walks the `NetworkPeer::mPeer` decorator chain starting at `batched_peer` to find the
/// underlying transport `NetworkPeer*` recorded in `onNewIncomingConnection`.
unsafe fn resolve_conn_id(batched_peer: usize) -> Option<u64> {
    if batched_peer < 0x10000 {
        return None;
    }
    if let Some(conn_id) = batched_peer_map().read().ok()?.get(&batched_peer).copied() {
        return Some(conn_id);
    }

    let raw_map = raw_peer_map().read().ok()?;
    let mut cur = batched_peer;
    let mut found = None;
    for _ in 0..MAX_PEER_CHAIN_HOPS {
        if let Some(&conn_id) = raw_map.get(&cur) {
            found = Some(conn_id);
            break;
        }
        let next = ptr::read((cur + NETWORK_PEER_MPEER_PTR_OFFSET) as *const usize);
        if next < 0x10000 || next == cur {
            break;
        }
        cur = next;
    }
    drop(raw_map);

    if let Some(conn_id) = found {
        if let Ok(mut cache) = batched_peer_map().write() {
            cache.insert(batched_peer, conn_id);
        }
    }
    found
}

/// Removes any `NetworkPeer*` entries associated with a closed connection.
pub fn forget_connection(conn_id: u64) {
    if let Ok(mut map) = batched_peer_map().write() {
        map.retain(|_, v| *v != conn_id);
    }
    if let Ok(mut map) = raw_peer_map().write() {
        map.retain(|_, v| *v != conn_id);
    }
}

pub struct Adapter {
    hook_ids: Vec<u64>,
}

impl Adapter {
    pub fn handles_inbound(&self) -> bool {
        true
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        if let Ok(mut slot) = active_ctx().write() {
            *slot = None;
        }
        for id in self.hook_ids.drain(..).rev() {
            let _ = pier_native::hook_remove(NativeHook {
                id,
                original: ptr::null_mut(),
            });
        }
        ORIG_RECEIVE_PACKET.store(ptr::null_mut(), Ordering::Release);
        ORIG_ON_NEW_INCOMING.store(ptr::null_mut(), Ordering::Release);
        if let Ok(mut map) = batched_peer_map().write() {
            map.clear();
        }
        if let Ok(mut map) = raw_peer_map().write() {
            map.clear();
        }
    }
}

unsafe extern "system" fn detour_on_new_incoming(
    this: *mut c_void,
    id: *const c_void,
    peer: *mut c_void,
    identity_public_key: *mut c_void,
) -> bool {
    let orig_ptr = ORIG_ON_NEW_INCOMING.load(Ordering::Acquire);
    if orig_ptr.is_null() {
        return false;
    }
    let orig: OnNewIncomingFn = mem::transmute(orig_ptr);

    // Read the raw `NetworkPeer*` from `std::shared_ptr<NetworkPeer>&&` BEFORE calling `orig`,
    // because `orig` moves out of `peer` and zeroes its pointer.
    let raw_peer = if !peer.is_null() {
        ptr::read(peer as *const usize)
    } else {
        0
    };
    let get_hash_ptr = FN_GET_HASH.load(Ordering::Acquire);
    let recorded = if raw_peer >= 0x10000 && !id.is_null() && !get_hash_ptr.is_null() {
        let get_hash: GetHashFn = mem::transmute(get_hash_ptr);
        let conn_id = get_hash(id);
        if let Ok(mut map) = raw_peer_map().write() {
            map.insert(raw_peer, conn_id);
        }
        true
    } else {
        false
    };

    let accepted = orig(this, id, peer, identity_public_key);
    if recorded && !accepted {
        if let Ok(mut map) = raw_peer_map().write() {
            map.remove(&raw_peer);
        }
    }
    accepted
}

unsafe extern "system" fn detour_receive_packet(
    this: *mut c_void,
    out: *mut MsvcString,
    timepoint: *const c_void,
) -> i32 {
    let orig_ptr = ORIG_RECEIVE_PACKET.load(Ordering::Acquire);
    if orig_ptr.is_null() {
        return 1; // DataStatus::NoData
    }
    let orig: ReceivePacketFn = mem::transmute(orig_ptr);

    loop {
        let status = orig(this, out, timepoint);
        if status != DATA_STATUS_HAS_DATA || out.is_null() {
            return status;
        }
        let keep = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            translate_inbound(this as usize, &mut *out)
        }))
        .unwrap_or(true);
        if keep {
            return status;
        }
        (&mut *out).clear();
    }
}

fn decode_packet_header(bytes: &[u8]) -> Option<(u16, usize)> {
    let mut header = 0u32;
    for (i, &byte) in bytes.iter().take(5).enumerate() {
        header |= u32::from(byte & 0x7F) << (7 * i);
        if (byte & 0x80) == 0 {
            return Some(((header & 0x3FF) as u16, i + 1));
        }
    }
    None
}

unsafe fn translate_version(ctx: &Context, conn_id: u64, packet: &mut MsvcString) {
    let data = packet.as_mut_slice();
    if data.len() < 6 {
        return;
    }
    let request = ids::REQUEST_NETWORK_SETTINGS;
    let login = ids::LOGIN;
    let (id, offset) = if data.len() == 6
        && data[0] == (0x80 | (request & 0x7F) as u8)
        && data[1] == (request >> 7) as u8
    {
        (request, 2usize)
    } else if data.len() > 6 && data[0] == login as u8 {
        (login, 1usize)
    } else {
        return;
    };

    if data[offset] != 0 || data[offset + 1] != 0 {
        return;
    }
    let client = u32::from(u16::from_be_bytes([data[offset + 2], data[offset + 3]]));
    let peer = ctx.peers.get(conn_id);
    let Some(server) = peer
        .lock()
        .ok()
        .and_then(|mut g| g.negotiate(&ctx.registry, id, client))
    else {
        return;
    };
    if client == server || server == 0 || server > u32::from(u16::MAX) {
        return;
    }
    let name = if id == ids::LOGIN {
        "Login"
    } else {
        "RequestNetworkSettings"
    };
    let msg = format!("native {client} -> {server}: {name} version translated");
    ctx.logger.info(&msg);
    ctx.file_log.write("INFO", &msg);
    let target = (server as u16).to_be_bytes();
    data[offset + 2] = target[0];
    data[offset + 3] = target[1];
}

/// Returns `true` to forward the packet (possibly rewritten), `false` to drop it.
unsafe fn translate_inbound(peer_ptr: usize, packet: &mut MsvcString) -> bool {
    let bytes = packet.as_slice();
    let Some((packet_id, header_len)) = decode_packet_header(bytes) else {
        return true;
    };
    let Some(ctx) = current_context() else {
        return true;
    };
    let Some(conn_id) = resolve_conn_id(peer_ptr) else {
        return true;
    };

    if packet_id == ids::REQUEST_NETWORK_SETTINGS || packet_id == ids::LOGIN {
        translate_version(&ctx, conn_id, packet);
        return true;
    }

    let body = &bytes[header_len..];
    let peer = ctx.peers.get(conn_id);
    let result = {
        let mut guard = peer.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.state.is_identified() || guard.state.is_native() {
            return true;
        }
        guard.packet(&ctx.registry, Direction::Serverbound, packet_id, body)
    };
    for notice in &result.notices {
        ctx.logger.info(notice);
        ctx.file_log.write("INFO", notice);
    }
    match result.outcome {
        Outcome::Unchanged => true,
        Outcome::Drop => false,
        Outcome::Rewritten(new_body) => {
            if new_body.as_slice() != body
                && !packet.replace_body(header_len, &new_body)
                && !WARNED_NO_GROW.swap(true, Ordering::AcqRel)
            {
                let msg = "native inbound rewrite could not grow std::string (assign/resize symbol missing); packet forwarded unchanged";
                ctx.logger.warn(msg);
                ctx.file_log.write("WARN", msg);
            }
            true
        }
    }
}

fn resolve_any(label: &str, candidates: &[&str]) -> Result<*mut c_void, String> {
    let mut last_err = String::new();
    for sym in candidates {
        match pier_native::resolve_symbol(sym) {
            Ok(ptr) if !ptr.is_null() => return Ok(ptr),
            Ok(_) => last_err = "null address".to_string(),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("cannot resolve {label} ({last_err})"))
}

fn attach(
    ctx: &ModContext,
    peers: Arc<Peers>,
    registry: Arc<Registry>,
    file_log: Arc<FileLogger>,
) -> Result<Adapter, String> {
    if !pier_native::enabled() {
        return Err(
            "Pier native_detour is disabled; set \"native_detour\": true in Pier config.json"
                .to_string(),
        );
    }

    let recv_addr = resolve_any("BatchedNetworkPeer::_receivePacket", SYM_RECEIVE_PACKET)?;
    let incoming_addr = resolve_any(
        "NetworkSystem::onNewIncomingConnection",
        SYM_ON_NEW_INCOMING,
    )?;
    let get_hash_addr = resolve_any("NetworkIdentifier::getHash", SYM_NET_ID_GET_HASH)?;

    if let Ok(assign_addr) = resolve_any("std::string::assign", SYM_STD_STRING_ASSIGN) {
        FN_STRING_ASSIGN.store(assign_addr, Ordering::Release);
    }
    if let Ok(resize_addr) = resolve_any("std::string::resize", SYM_STD_STRING_RESIZE) {
        FN_STRING_RESIZE.store(resize_addr, Ordering::Release);
    }
    FN_GET_HASH.store(get_hash_addr, Ordering::Release);

    let context = Arc::new(Context {
        peers,
        registry,
        logger: ctx.logger(),
        file_log,
    });
    if let Ok(mut slot) = active_ctx().write() {
        *slot = Some(context);
    }

    let mut installed = Vec::with_capacity(2);
    let rollback = |hooks: Vec<u64>| {
        if let Ok(mut slot) = active_ctx().write() {
            *slot = None;
        }
        for id in hooks.into_iter().rev() {
            let _ = pier_native::hook_remove(NativeHook {
                id,
                original: ptr::null_mut(),
            });
        }
        ORIG_RECEIVE_PACKET.store(ptr::null_mut(), Ordering::Release);
        ORIG_ON_NEW_INCOMING.store(ptr::null_mut(), Ordering::Release);
    };

    let incoming_hook = unsafe {
        pier_native::hook_install(
            incoming_addr,
            detour_on_new_incoming as *mut c_void,
            PRIORITY_HIGH,
        )
    }
    .map_err(|e| {
        rollback(Vec::new());
        format!("hook NetworkSystem::onNewIncomingConnection failed: {e}")
    })?;
    ORIG_ON_NEW_INCOMING.store(incoming_hook.original, Ordering::Release);
    installed.push(incoming_hook.id);

    let recv_hook = unsafe {
        pier_native::hook_install(
            recv_addr,
            detour_receive_packet as *mut c_void,
            PRIORITY_NORMAL,
        )
    }
    .map_err(|e| {
        rollback(installed.clone());
        format!("hook BatchedNetworkPeer::_receivePacket failed: {e}")
    })?;
    ORIG_RECEIVE_PACKET.store(recv_hook.original, Ordering::Release);
    installed.push(recv_hook.id);

    Ok(Adapter {
        hook_ids: installed,
    })
}

/// 在满足 2225 NetherNet 条件时启用纯 Rust 原生协商与入站包改写。
pub fn enable(
    ctx: &ModContext,
    config: &Config,
    peers: Arc<Peers>,
    registry: Arc<Registry>,
    file_log: Arc<FileLogger>,
) -> Option<Adapter> {
    let logger = ctx.logger();
    if registry.server_protocol() != PIER_SERVER || config.network != Network::NetherNet {
        let msg = "native negotiation off: requires 2225 NetherNet; BDS handles version checks";
        logger.info(msg);
        file_log.write("INFO", msg);
        return None;
    }
    if std::env::var_os("CROSSBIND_NATIVE_NEGOTIATION").is_some_and(|v| v != "1") {
        let msg = "native negotiation off by configuration; BDS handles version checks";
        logger.info(msg);
        file_log.write("INFO", msg);
        return None;
    }
    let clients: Vec<String> = registry
        .supported_clients()
        .into_iter()
        .map(|p| p.to_string())
        .collect();
    let route_list = clients.join(" / ");
    match attach(ctx, peers, registry, Arc::clone(&file_log)) {
        Ok(adapter) => {
            let msg = format!(
                "native negotiation + inbound rewrite active (pure-Rust via Pier native_detour): NetherNet {route_list} -> 2225; BDS handles authentication"
            );
            logger.info(&msg);
            file_log.write("INFO", &msg);
            Some(adapter)
        }
        Err(err) => {
            let msg = format!("native negotiation off: {err}; BDS handles version checks");
            logger.warn(&msg);
            file_log.write("WARN", &msg);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct FakeNetworkPeer {
        vtable: usize,
        inner_ptr: usize,
        inner_ctrl: usize,
    }

    #[test]
    fn decodes_varint_packet_headers() {
        assert_eq!(decode_packet_header(&[0x01, 0x00]), Some((1, 1)));
        assert_eq!(decode_packet_header(&[0xC1, 0x01, 0x00]), Some((193, 2)));
        assert_eq!(decode_packet_header(&[]), None);
    }

    #[test]
    fn msvc_string_sso_clear_and_replace_in_place() {
        let mut s = MsvcString {
            buf: MsvcStringBuf {
                inline_buf: [0; 16],
            },
            size: 6,
            cap: 15,
        };
        unsafe {
            s.buf.inline_buf[..6].copy_from_slice(&[0xC1, 0x01, 0, 0, 0x08, 0x79]);
            assert_eq!(s.as_slice(), &[0xC1, 0x01, 0, 0, 0x08, 0x79]);
            assert!(s.replace_body(2, &[1, 2, 3]));
            assert_eq!(s.as_slice(), &[0xC1, 0x01, 1, 2, 3]);
            s.clear();
            assert_eq!(s.as_slice(), &[] as &[u8]);
        }
    }

    #[test]
    fn walks_mpeer_chain_to_raw_peer_and_cleans_up() {
        let raw = FakeNetworkPeer {
            vtable: 0x1,
            inner_ptr: 0,
            inner_ctrl: 0,
        };
        let encrypted = FakeNetworkPeer {
            vtable: 0x2,
            inner_ptr: &raw as *const _ as usize,
            inner_ctrl: 0,
        };
        let compressed = FakeNetworkPeer {
            vtable: 0x3,
            inner_ptr: &encrypted as *const _ as usize,
            inner_ctrl: 0,
        };
        let batched = FakeNetworkPeer {
            vtable: 0x4,
            inner_ptr: &compressed as *const _ as usize,
            inner_ctrl: 0,
        };
        let raw_addr = &raw as *const _ as usize;
        let batched_addr = &batched as *const _ as usize;
        raw_peer_map()
            .write()
            .unwrap()
            .insert(raw_addr, 0xDEAD_BEEF);
        unsafe {
            assert_eq!(resolve_conn_id(batched_addr), Some(0xDEAD_BEEF));
            // Cached lookup should still return the same conn_id.
            assert_eq!(resolve_conn_id(batched_addr), Some(0xDEAD_BEEF));
        }
        forget_connection(0xDEAD_BEEF);
        unsafe {
            assert_eq!(resolve_conn_id(batched_addr), None);
        }
    }
}
