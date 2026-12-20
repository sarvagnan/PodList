//! Strict server origin validation, pairing link parsing, and credential storage
//! matching `HttpTransport.swift` and `ServerAccess.swift`.

use crate::platform::{SecretError, SecretsStore};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessError {
    InvalidOrigin,
    InvalidLink,
    Storage(String),
    ServerIdentityMismatch,
    PairingFailed(String),
}

impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrigin => f.write_str("Enter a valid HTTPS PodList server address."),
            Self::InvalidLink => f.write_str("Use the pairing link from this server."),
            Self::Storage(msg) => write!(
                f,
                "Could not save this device credential. Check keyring access ({msg})."
            ),
            Self::ServerIdentityMismatch => f.write_str(
                "This address now belongs to another server. Your Library has not been sent.",
            ),
            Self::PairingFailed(msg) => write!(f, "Pairing failed: {msg}"),
        }
    }
}

impl std::error::Error for AccessError {}

impl From<SecretError> for AccessError {
    fn from(e: SecretError) -> Self {
        Self::Storage(e.0)
    }
}

/// Validated PodList server origin (strict HTTPS, or loopback HTTP when allowed).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerAddress {
    origin: String,
    url: Url,
}

impl ServerAddress {
    pub fn parse(input: &str, allow_insecure_localhost: bool) -> Result<Self, AccessError> {
        let trimmed = input.trim();
        let mut parsed = Url::parse(trimmed).map_err(|_| AccessError::InvalidOrigin)?;
        let scheme = parsed.scheme().to_ascii_lowercase();
        let host = parsed
            .host_str()
            .ok_or(AccessError::InvalidOrigin)?
            .to_ascii_lowercase();
        if host.is_empty()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !(parsed.path().is_empty() || parsed.path() == "/")
        {
            return Err(AccessError::InvalidOrigin);
        }
        let is_loopback = matches!(
            host.as_str(),
            "localhost" | "127.0.0.1" | "[::1]" | "10.0.2.2"
        );
        let scheme_ok =
            scheme == "https" || (allow_insecure_localhost && scheme == "http" && is_loopback);
        if !scheme_ok {
            return Err(AccessError::InvalidOrigin);
        }
        parsed.set_path("");
        let origin = parsed.as_str().trim_end_matches('/').to_string();
        Ok(Self {
            origin,
            url: parsed,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    pub fn api_url(&self, path: &str) -> Result<Url, AccessError> {
        if !path.starts_with("/api/") {
            return Err(AccessError::InvalidOrigin);
        }
        let full = format!("{}{path}", self.origin);
        let parsed = Url::parse(&full).map_err(|_| AccessError::InvalidOrigin)?;
        if parsed.scheme() != self.url.scheme()
            || parsed.host_str() != self.url.host_str()
            || parsed.port_or_known_default() != self.url.port_or_known_default()
        {
            return Err(AccessError::InvalidOrigin);
        }
        Ok(parsed)
    }

    pub fn websocket_url(&self, path: &str) -> Result<String, AccessError> {
        let api = self.api_url(path)?;
        let ws_scheme = if api.scheme() == "https" { "wss" } else { "ws" };
        let rest = api
            .as_str()
            .strip_prefix(api.scheme())
            .unwrap_or(api.as_str());
        Ok(format!("{ws_scheme}{rest}"))
    }
}

/// Parsed pairing link of the form `https://host/devices#pair=<code>&server=<uuid>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingLink {
    pub origin: String,
    pub code: String,
    pub server_id: String,
}

impl PairingLink {
    pub fn parse(input: &str) -> Option<Self> {
        let mut parsed = Url::parse(input.trim()).ok()?;
        if parsed.path() != "/devices" {
            return None;
        }
        let fragment = parsed.fragment()?.to_string();
        let mut code = None;
        let mut server_id = None;
        for (k, v) in url::form_urlencoded::parse(fragment.as_bytes()) {
            match k.as_ref() {
                "pair" if !v.is_empty() => code = Some(v.into_owned()),
                "server" if Uuid::parse_str(&v).is_ok() => server_id = Some(v.into_owned()),
                _ => {}
            }
        }
        let code = code?;
        let server_id = server_id?;
        parsed.set_fragment(None);
        parsed.set_path("");
        let addr = ServerAddress::parse(parsed.as_str(), true).ok()?;
        Some(Self {
            origin: addr.origin().to_string(),
            code,
            server_id,
        })
    }
}

/// Stored per-server device token and verified server identity UUID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSession {
    pub token: String,
    pub server_id: String,
}

/// Manages per-origin server credentials backed by [`SecretsStore`].
#[derive(Clone)]
pub struct ServerAccess {
    store: Arc<dyn SecretsStore>,
    cache: Arc<Mutex<HashMap<String, ServerSession>>>,
}

impl ServerAccess {
    pub fn new(store: Arc<dyn SecretsStore>) -> Self {
        Self {
            store,
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn lookup(&self, origin: &str) -> Option<ServerSession> {
        if let Ok(guard) = self.cache.lock()
            && let Some(cached) = guard.get(origin)
        {
            return Some(cached.clone());
        }
        let raw = self.store.read(origin).ok().flatten()?;
        let session: ServerSession = serde_json::from_str(&raw).ok()?;
        if let Ok(mut guard) = self.cache.lock() {
            guard.insert(origin.to_string(), session.clone());
        }
        Some(session)
    }

    pub fn save(&self, origin: &str, session: ServerSession) -> Result<(), AccessError> {
        let json =
            serde_json::to_string(&session).map_err(|e| AccessError::Storage(e.to_string()))?;
        self.store.write(origin, &json)?;
        if let Ok(mut guard) = self.cache.lock() {
            guard.insert(origin.to_string(), session);
        }
        Ok(())
    }

    pub fn clear(&self, origin: &str) -> Result<(), AccessError> {
        self.store.delete(origin)?;
        if let Ok(mut guard) = self.cache.lock() {
            guard.remove(origin);
        }
        Ok(())
    }

    pub fn bearer_header(&self, origin: &str) -> Option<String> {
        self.lookup(origin).map(|s| format!("Bearer {}", s.token))
    }

    /// Verify pairing input (either raw code or full pairing link), redeem via
    /// `POST /api/access`, verify server identity continuity, and save credential.
    pub fn pair_with_transport(
        &self,
        address: &ServerAddress,
        input: &str,
        device_name: &str,
        post_access: impl FnOnce(&str) -> Result<String, String>,
    ) -> Result<ServerSession, AccessError> {
        let origin = address.origin();
        let trimmed = input.trim();
        let link = PairingLink::parse(trimmed);
        if trimmed.contains("://") && link.as_ref().map(|l| l.origin.as_str()) != Some(origin) {
            return Err(AccessError::InvalidLink);
        }
        let previous = self.lookup(origin);
        if let (Some(prev), Some(l)) = (&previous, &link)
            && prev.server_id != l.server_id
        {
            return Err(AccessError::ServerIdentityMismatch);
        }

        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct PairBody<'a> {
            action: &'static str,
            native: bool,
            code: &'a str,
            name: &'a str,
            server_id: Option<&'a str>,
        }

        let expected_server_id = previous
            .as_ref()
            .map(|p| p.server_id.as_str())
            .or_else(|| link.as_ref().map(|l| l.server_id.as_str()));
        let code = link.as_ref().map(|l| l.code.as_str()).unwrap_or(trimmed);
        let payload = serde_json::to_string(&PairBody {
            action: "pair",
            native: true,
            code,
            name: device_name,
            server_id: expected_server_id,
        })
        .map_err(|e| AccessError::PairingFailed(e.to_string()))?;

        let response = post_access(&payload).map_err(AccessError::PairingFailed)?;
        let session: ServerSession = serde_json::from_str(&response)
            .map_err(|_| AccessError::PairingFailed("Invalid server pairing response.".into()))?;
        if session.token.is_empty() {
            return Err(AccessError::PairingFailed("Empty session token.".into()));
        }
        if let Some(expected) = expected_server_id
            && session.server_id != expected
        {
            return Err(AccessError::ServerIdentityMismatch);
        }
        self.save(origin, session.clone())?;
        Ok(session)
    }

    /// Request a one-time `/devices#manage=<ticket>` panel URL via `POST /api/access`.
    pub fn panel_url_with_transport(
        &self,
        address: &ServerAddress,
        post_access: impl FnOnce(&str) -> Result<String, String>,
    ) -> Result<String, AccessError> {
        #[derive(Deserialize)]
        struct PanelResponse {
            ticket: String,
        }
        let response = post_access(r#"{"action":"panel"}"#).map_err(AccessError::PairingFailed)?;
        let parsed: PanelResponse = serde_json::from_str(&response)
            .map_err(|_| AccessError::PairingFailed("Invalid server panel response.".into()))?;
        if parsed.ticket.is_empty() {
            return Err(AccessError::PairingFailed("Empty panel ticket.".into()));
        }
        let encoded: String =
            url::form_urlencoded::byte_serialize(parsed.ticket.as_bytes()).collect();
        Ok(format!("{}/devices#manage={encoded}", address.origin()))
    }
}
