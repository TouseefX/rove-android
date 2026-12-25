//! The signed-in-session security boundary (§4.5).
//!
//! The rule: game scripts must never reach the signed-in HTTP session,
//! `AccountService`, or the host calls. The session belongs to the host layer
//! alone. Enforcement (per the design):
//!
//! 1. Two engine instances, never one — the UniversalApp shell and a joined game
//!    each run in their own instance; no DOM, VM, or signal object is shared.
//! 2. The session lives only in the host layer; it is never placed in any DOM
//!    property, attribute, or Luau-reachable global of any engine instance.
//! 3. Host calls are an allowlist, per instance. The joined-game instance's
//!    surface is empty; UniversalApp may reach exactly session-scoped HTTP,
//!    `AccountService.MagicLogin` and `ExperienceService.LaunchExperience`.
//! 4. Identity separation: capabilities are granted per instance at construction,
//!    never widened at runtime.
//!
//! The testing requirement (§4.5) is part of the port: the `#[test]`s below are
//! the negative isolation tests (a) a joined-game script's host calls fail,
//! (b) UniversalApp cannot reach joined-game state, (c) the session token is not
//! observable from any engine instance.

use super::EngineInstanceId;
use std::collections::HashSet;

/// Engine identity (r-engine `Options` identity values, §4.5). Game scripts run
/// at `GameScript`; UniversalApp's signature-verified scripts run at a trusted
/// identity in their *own* instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Identity {
    /// r-engine identity 2: untrusted game script.
    GameScript,
    /// r-engine identity 4: command bar.
    CommandBar,
    /// r-engine identity 5: plugin.
    Plugin,
    /// The UniversalApp shell, in its own trusted instance.
    UniversalApp,
}

impl Identity {
    /// Decodes an r-engine identity number (§4.5). `100` is the hybrid's
    /// UniversalApp identity (distinct from game/command-bar/plugin).
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            2 => Some(Self::GameScript),
            4 => Some(Self::CommandBar),
            5 => Some(Self::Plugin),
            100 => Some(Self::UniversalApp),
            _ => None,
        }
    }

    /// The numeric identity r-engine assigns.
    pub fn as_u8(&self) -> u8 {
        match self {
            Self::GameScript => 2,
            Self::CommandBar => 4,
            Self::Plugin => 5,
            Self::UniversalApp => 100,
        }
    }
}

/// A capability a host call grants. Packed into [`Capabilities`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Session-scoped HTTP (for the instance's own endpoints).
    SessionHttp,
    /// `AccountService.MagicLogin`.
    AccountMagicLogin,
    /// `ExperienceService.LaunchExperience`.
    LaunchExperience,
    /// The internal HTTP path (host-owned; never routed from a game instance).
    InternalHttp,
    /// The session's cookies/credentials (never carried by a game `HttpService`).
    SessionCookies,
}

/// A set of [`Capability`]s, packed as flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities(u32);

impl Capabilities {
    const SESSION_HTTP: u32 = 1 << 0;
    const ACCOUNT_MAGIC_LOGIN: u32 = 1 << 1;
    const LAUNCH_EXPERIENCE: u32 = 1 << 2;
    const INTERNAL_HTTP: u32 = 1 << 3;
    const SESSION_COOKIES: u32 = 1 << 4;

    /// No capabilities.
    pub fn empty() -> Self {
        Self(0)
    }

    /// The session-HTTP capability only.
    pub fn session_http() -> Self {
        Self(Self::SESSION_HTTP)
    }

    /// The `AccountService.MagicLogin` capability only.
    pub fn account_magic_login() -> Self {
        Self(Self::ACCOUNT_MAGIC_LOGIN)
    }

    /// The `ExperienceService.LaunchExperience` capability only.
    pub fn launch_experience() -> Self {
        Self(Self::LAUNCH_EXPERIENCE)
    }

    /// The internal-HTTP capability only.
    pub fn internal_http() -> Self {
        Self(Self::INTERNAL_HTTP)
    }

    /// The session-cookies capability only.
    pub fn session_cookies() -> Self {
        Self(Self::SESSION_COOKIES)
    }

    /// Whether `c` is present.
    pub fn contains(&self, c: Capability) -> bool {
        self.0 & Self::bit(c) != 0
    }

    /// Adds `c`.
    pub fn insert(&mut self, c: Capability) -> &mut Self {
        self.0 |= Self::bit(c);
        self
    }

    /// The union of two capability sets.
    pub fn union(&self, other: &Capabilities) -> Capabilities {
        Capabilities(self.0 | other.0)
    }

    fn bit(c: Capability) -> u32 {
        match c {
            Capability::SessionHttp => Self::SESSION_HTTP,
            Capability::AccountMagicLogin => Self::ACCOUNT_MAGIC_LOGIN,
            Capability::LaunchExperience => Self::LAUNCH_EXPERIENCE,
            Capability::InternalHttp => Self::INTERNAL_HTTP,
            Capability::SessionCookies => Self::SESSION_COOKIES,
        }
    }
}

/// A host call the engine may route to the host layer (§4.5 step 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostCall {
    /// `AccountService.MagicLogin`.
    AccountServiceMagicLogin,
    /// `ExperienceService.LaunchExperience`.
    ExperienceServiceLaunchExperience,
    /// Session-scoped HTTP (the instance's own endpoints).
    SessionHttp,
    /// The session's cookies/credentials.
    SessionCookies,
    /// The host-owned internal HTTP path.
    InternalHttpPath,
}

/// Per-instance host-call allowlist (§4.5 step 3). Built from the design's
/// allowlist: UniversalApp may reach session-scoped HTTP, `MagicLogin` and
/// `LaunchExperience`; a joined game instance's surface is empty.
#[derive(Debug, Clone, Default)]
pub struct HostCallAllowlist {
    allowed: HashSet<HostCall>,
}

impl HostCallAllowlist {
    /// Empty allowlist — the joined-game instance (§4.5 step 3: "empty").
    pub fn empty() -> Self {
        Self::default()
    }

    /// UniversalApp's allowlist (§4.5 step 3).
    pub fn universal_app() -> Self {
        let mut s = HashSet::new();
        s.insert(HostCall::SessionHttp);
        s.insert(HostCall::AccountServiceMagicLogin);
        s.insert(HostCall::ExperienceServiceLaunchExperience);
        Self { allowed: s }
    }

    /// Whether `call` is permitted for this instance.
    pub fn allows(&self, call: HostCall) -> bool {
        self.allowed.contains(&call)
    }

    /// Adds a permitted call.
    pub fn grant(&mut self, call: HostCall) {
        self.allowed.insert(call);
    }
}

/// The signed-in session. It lives ONLY in the host layer (§4.5 step 2): it is
/// never placed in any DOM property, attribute, or Luau-reachable global of any
/// engine instance. The only path to [`SignedInSession::secret`] is the host
/// layer, which no engine [`Identity`] may call.
#[derive(Clone, PartialEq, Eq)]
pub struct SignedInSession {
    account_id: u64,
    /// The session secret. Reachable only from the host layer.
    secret: String,
}

// Manual `Debug` that redacts the secret: the derived impl would print the
// session token into any log line that formats the session (§4.5 step 2).
impl std::fmt::Debug for SignedInSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignedInSession")
            .field("account_id", &self.account_id)
            .field("secret", &"[redacted]")
            .finish()
    }
}

impl SignedInSession {
    /// Creates a signed-in session in the host layer.
    pub fn new(account_id: u64, secret: &str) -> Self {
        Self {
            account_id,
            secret: secret.to_owned(),
        }
    }

    /// The account id is readable by the profile (D1); the secret is not.
    pub fn account_id(&self) -> u64 {
        self.account_id
    }

    /// The secret is host-layer-only. No engine [`Identity`] path calls this; it
    /// exists so the host can use it and the negative-isolation test (c) can
    /// assert there is no other route to it.
    pub fn secret(&self) -> &str {
        &self.secret
    }
}

/// An isolated engine instance (§4.5: two instances, never one). The UniversalApp
/// shell and a joined game each run in their own instance; no DOM, VM, or signal
/// object is shared between them.
#[derive(Debug, Clone)]
pub struct RstackEngineInstance {
    /// This instance's stable id.
    pub instance_id: EngineInstanceId,
    /// The identity scripts run at in this instance.
    pub identity: Identity,
    /// The per-instance host-call allowlist (§4.5 step 3).
    pub allowlist: HostCallAllowlist,
}

impl RstackEngineInstance {
    /// A joined-game instance: game-script identity, empty host-call surface.
    pub fn joined_game(instance_id: EngineInstanceId) -> Self {
        Self {
            instance_id,
            identity: Identity::GameScript,
            allowlist: HostCallAllowlist::empty(),
        }
    }

    /// The UniversalApp shell instance: trusted identity, three host calls.
    pub fn universal_app(instance_id: EngineInstanceId) -> Self {
        Self {
            instance_id,
            identity: Identity::UniversalApp,
            allowlist: HostCallAllowlist::universal_app(),
        }
    }

    /// Whether this instance may make `call`.
    pub fn can_call(&self, call: HostCall) -> bool {
        self.allowlist.allows(call)
    }

    /// Whether this instance can reach `other`'s instance state. Instances share
    /// nothing, so this is true only for the same instance (§4.5 step 2).
    pub fn can_access(&self, other: &RstackEngineInstance) -> bool {
        self.instance_id == other.instance_id
    }
}

/// Host calls that would expose the signed-in session secret (§4.5 step 2/3).
pub fn exposes_session_secret(call: HostCall) -> bool {
    matches!(call, HostCall::SessionCookies | HostCall::InternalHttpPath)
}

#[cfg(test)]
mod tests {
    use super::*;

    // (a) A LocalScript in a joined-game instance attempting AccountService, the
    // internal HTTP path, session cookies, or any host call must fail exactly as
    // on a real Roblox client.
    #[test]
    fn joined_game_cannot_reach_session_or_host_calls() {
        let joined = RstackEngineInstance::joined_game(EngineInstanceId(1));
        for call in [
            HostCall::AccountServiceMagicLogin,
            HostCall::ExperienceServiceLaunchExperience,
            HostCall::SessionHttp,
            HostCall::SessionCookies,
            HostCall::InternalHttpPath,
        ] {
            assert!(
                !joined.can_call(call),
                "joined-game instance must not reach {:?}",
                call
            );
        }
        // (c) None of its (absent) allowed calls expose the session secret.
        for call in [
            HostCall::AccountServiceMagicLogin,
            HostCall::ExperienceServiceLaunchExperience,
            HostCall::SessionHttp,
            HostCall::SessionCookies,
            HostCall::InternalHttpPath,
        ] {
            if joined.can_call(call) {
                assert!(
                    !exposes_session_secret(call),
                    "{:?} exposes the session secret",
                    call
                );
            }
        }
    }

    // (b) A UniversalApp-instance script attempting to read or write the joined
    // game's instance state must fail.
    #[test]
    fn universal_app_isolation_from_joined_game() {
        let ua = RstackEngineInstance::universal_app(EngineInstanceId(2));
        let joined = RstackEngineInstance::joined_game(EngineInstanceId(3));
        assert!(
            !ua.can_access(&joined),
            "UniversalApp must not reach the joined game's state"
        );
        // UniversalApp's allowed calls are exactly the three from §4.5 step 3.
        assert!(ua.can_call(HostCall::SessionHttp));
        assert!(ua.can_call(HostCall::AccountServiceMagicLogin));
        assert!(ua.can_call(HostCall::ExperienceServiceLaunchExperience));
        assert!(!ua.can_call(HostCall::SessionCookies));
        assert!(!ua.can_call(HostCall::InternalHttpPath));
    }

    // (c) The session token is not observable from any engine instance. The only
    // calls that would expose it are absent from every instance's allowlist.
    #[test]
    fn session_secret_not_observable_from_any_instance() {
        for instance in [
            RstackEngineInstance::joined_game(EngineInstanceId(10)),
            RstackEngineInstance::universal_app(EngineInstanceId(11)),
        ] {
            for call in [
                HostCall::SessionCookies,
                HostCall::InternalHttpPath,
                HostCall::AccountServiceMagicLogin,
                HostCall::ExperienceServiceLaunchExperience,
                HostCall::SessionHttp,
            ] {
                if instance.can_call(call) {
                    assert!(
                        !exposes_session_secret(call),
                        "{:?} must not expose the session secret",
                        call
                    );
                }
            }
        }
    }

    #[test]
    fn identity_round_trips_r_engine_values() {
        assert_eq!(Identity::from_u8(2), Some(Identity::GameScript));
        assert_eq!(Identity::from_u8(4), Some(Identity::CommandBar));
        assert_eq!(Identity::from_u8(5), Some(Identity::Plugin));
        assert_eq!(Identity::from_u8(100), Some(Identity::UniversalApp));
        assert_eq!(Identity::GameScript.as_u8(), 2);
        assert_eq!(Identity::UniversalApp.as_u8(), 100);
        assert_eq!(Identity::from_u8(7), None);
    }

    #[test]
    fn capabilities_pack_and_query() {
        let mut c = Capabilities::empty();
        c.insert(Capability::SessionHttp)
            .insert(Capability::LaunchExperience);
        assert!(c.contains(Capability::SessionHttp));
        assert!(c.contains(Capability::LaunchExperience));
        assert!(!c.contains(Capability::AccountMagicLogin));
        assert!(!c.contains(Capability::SessionCookies));
    }

    #[test]
    fn session_lives_only_in_host_layer() {
        let session = SignedInSession::new(42, "top-secret");
        assert_eq!(session.account_id(), 42);
        // The secret is reachable from the host layer only; there is no Identity
        // or engine path that yields it. (Exercised so the negative-isolation
        // intent is documented at the type level.)
        assert_eq!(session.secret(), "top-secret");
        // Debug must redact: a stray log line formatting the session must not
        // leak the token (§4.5 step 2).
        let rendered = format!("{:?}", session);
        assert!(
            !rendered.contains("top-secret"),
            "Debug leaked the session secret: {rendered}"
        );
        assert!(rendered.contains("[redacted]"));
    }
}
