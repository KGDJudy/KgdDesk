//! OHOS（KaihongOS 等 OpenHarmony 发行版）上的 WebRTC 空实现。
//!
//! webrtc-rs 会拖入 nix 0.26，而 nix 在 ohos 目标上引用了 libc 未提供的符号
//! （`O_FSYNC`、`mq_open`、`aio_*`、`FDPIC_FUNCPTRS` 等），整条依赖链编不过。
//! KaihongOS 端也不做 P2P，一律走中继/直连 TCP，因此这里提供签名一致的
//! `WebRTCStream`，让 `stream.rs` / `socket_client.rs` / 上层 client 代码原样编译：
//!
//! * `new()` 永远返回错误 → 上层 `should_create_webrtc_offerer()` /
//!   `webrtc_viable` 自然为 false，任何一条 WebRTC 路径都不会真正启动；
//! * 其余方法返回中性值，不会 panic。
//!
//! 若后续要在鸿蒙上做 P2P，替换本文件即可，接口无需改动。

#![allow(unused_variables)]

use crate::ResultType;
use bytes::{Bytes, BytesMut};
use sodiumoxide::crypto::secretbox::Key;
use std::sync::Arc;

/// 与真实实现同名的空壳。
#[derive(Clone, Default)]
pub struct WebRTCStream {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    session_key: String,
    local_endpoint: String,
}

impl WebRTCStream {
    /// 永远失败：OHOS 端不启用 WebRTC 传输。
    pub async fn new(
        remote_endpoint: &str,
        force_relay: bool,
        ms_timeout: u64,
    ) -> ResultType<Self> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    /// OHOS 上没有可用的 TURN 配置。
    pub fn has_turn_server() -> bool {
        false
    }

    /// 保留少量公共 STUN，方便设置项展示；实际不会被使用。
    pub fn default_stun_servers() -> Vec<String> {
        vec!["stun:stun.l.google.com:19302".to_owned()]
    }

    /// 端点（SDP 信封）是否声明了 `ice_policy: all`。
    /// 空端点按「未声明」处理，与真实实现一致。
    pub fn endpoint_declares_all_ice(endpoint: &str) -> bool {
        if endpoint.is_empty() {
            return true;
        }
        let decoded = crate::sodiumoxide::base64::decode(
            endpoint,
            crate::sodiumoxide::base64::Variant::Original,
        )
        .map(|v| String::from_utf8_lossy(&v).to_string())
        .unwrap_or_default();
        let text = if decoded.is_empty() {
            endpoint.to_owned()
        } else {
            decoded
        };
        !text.contains("\"ice_policy\":\"relay\"")
    }

    pub fn local_endpoint(&self) -> &str {
        &self.inner.local_endpoint
    }

    pub async fn get_local_endpoint(&self) -> ResultType<String> {
        Ok(self.inner.local_endpoint.clone())
    }

    pub fn session_key(&self) -> &str {
        &self.inner.session_key
    }

    /// 空实现：never yields a receiver，上层据此认为没有 ICE 需要桥接。
    pub fn take_local_ice_rx(&self) -> Option<crate::tokio::sync::mpsc::UnboundedReceiver<String>> {
        None
    }

    pub async fn set_remote_endpoint(&self, endpoint: &str) -> ResultType<()> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    pub async fn add_remote_ice_candidate(&self, candidate_json: &str) -> ResultType<()> {
        Ok(())
    }

    pub async fn is_relayed(&self) -> Option<bool> {
        Some(false)
    }

    pub async fn is_remote_ipv6(&self) -> Option<bool> {
        None
    }

    pub async fn wait_connected(&mut self, ms: u64) -> ResultType<()> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    pub async fn close(&self) {}

    pub fn close_detached(&self) {}

    pub fn close_detached_with<T: Send + 'static>(&self, keep: T) {}

    pub async fn local_dtls_fingerprint(&self) -> ResultType<String> {
        Ok(String::new())
    }

    pub async fn remote_dtls_fingerprint(&self) -> ResultType<String> {
        Ok(String::new())
    }

    pub fn set_send_timeout(&mut self, ms: u64) {}

    pub fn set_raw(&mut self) {}

    pub fn set_max_packet_length(&mut self, n: usize) {}

    pub fn set_key(&mut self, key: Key) {}

    pub fn rx_progress(&self) -> u64 {
        0
    }

    pub fn is_disconnected(&self) -> bool {
        true
    }

    pub fn is_secured(&self) -> bool {
        false
    }

    pub async fn send_bytes(&mut self, bytes: Bytes) -> ResultType<()> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    pub async fn send_raw(&mut self, msg: Vec<u8>) -> ResultType<()> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    pub async fn next(&mut self) -> Option<Result<BytesMut, std::io::Error>> {
        None
    }

    pub async fn next_timeout(
        &mut self,
        ms: u64,
    ) -> Option<Result<BytesMut, std::io::Error>> {
        crate::sleep(ms as f32 / 1000.0).await;
        None
    }

    pub async fn send(&mut self, msg: &impl protobuf::Message) -> ResultType<()> {
        Err(crate::anyhow::anyhow!(
            "WebRTC is not available on this platform"
        ))
    }

    pub fn local_addr(&self) -> std::net::SocketAddr {
        std::net::SocketAddr::from(([0, 0, 0, 0], 0))
    }
}

/// 判断一个字符串是否是 WebRTC 信封（Base64 的 SDP 信封以固定前缀开头）。
/// OHOS 上永远返回 false，让所有 `is_webrtc_endpoint` 分支走普通 TCP 路径。
pub fn is_webrtc_endpoint(endpoint: &str) -> bool {
    false
}
