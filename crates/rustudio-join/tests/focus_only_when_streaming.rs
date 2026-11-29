//! Focus is enabled by default, but only sessions with a received region queue it.
//! These tests use explicit policies rather than racing on process environment.

use rustudio_join::session::{Outbound, Session, REPLICATION_APPLICATION, REPLICATION_CHANNEL};

#[test]
fn focus_is_enabled_by_default_without_environment() {
    // Isolate the environment from the rest of the parallel test process.
    const CHILD: &str = "ROVE_FOCUS_DEFAULT_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        assert!(std::env::var_os("ROVE_SEND_FOCUS").is_none());
        let mut session = Session::new();
        session.note_regions_for_test(&[serde_json::json!({"coordinate": [0, 0, 0]})]);
        assert_eq!(session.focus_sent, 1);
        assert_eq!(session.outbound.len(), 1);
    } else {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "focus_is_enabled_by_default_without_environment"])
            .env(CHILD, "1")
            .env_remove("ROVE_SEND_FOCUS")
            .status()
            .unwrap();
        assert!(status.success());
    }
}

#[test]
fn focus_disabled_even_after_region_and_forced_requests() {
    let mut session = Session::with_focus_enabled(false);
    session.note_regions_for_test(&[serde_json::json!({"coordinate": [0, 0, 0]})]);
    assert!(session.streamer_seen);
    assert_eq!(session.regions, 1);
    assert!(!session.refocus(Some([0.0, 5.0, 0.0])));
    assert!(!session.request_focus([64.0, 5.0, 0.0], true));
    assert!(!session.refocus(None));
    assert_eq!(session.focus_sent, 0);
    assert!(session.outbound.is_empty());
}

#[test]
fn opt_in_still_requires_a_region() {
    let mut session = Session::with_focus_enabled(true);
    assert!(!session.refocus(Some([0.0, 5.0, 0.0])));
    assert!(!session.request_focus([0.0, 5.0, 0.0], true));
    assert_eq!(session.focus_sent, 0);
    assert!(session.outbound.is_empty());
}

#[test]
fn stationary_editor_position_does_not_prevent_timeout_refresh() {
    use rustudio_join::session::FOCUS_REFRESH;
    use std::time::{Duration, Instant};

    let mut session = Session::with_focus_enabled(true);
    session.note_regions_for_test(&[serde_json::json!({"coordinate": [0, 0, 0]})]);
    assert!(!session.refocus(Some([33.0, 32.0, 32.0])));
    assert_eq!(session.focus_sent, 1);
    session.focus_at = Some(Instant::now() - FOCUS_REFRESH - Duration::from_millis(1));
    assert!(session.refocus(Some([34.0, 32.0, 32.0])));
    assert_eq!(session.focus_sent, 2);
    assert_eq!(session.focus_last_sent, Some([34.0, 32.0, 32.0]));
    assert!(!session.refocus(Some([34.0, 32.0, 32.0])));
    assert_eq!(session.focus_sent, 2, "no refresh flood before the next deadline");
    let Outbound::Reply(REPLICATION_APPLICATION, REPLICATION_CHANNEL, payload) = session.outbound.last().unwrap() else { panic!("focus packet"); };
    assert_eq!(&payload[..2], &[131, 26]);
    assert_eq!(f32::from_le_bytes(payload[7..11].try_into().unwrap()), 34.0);
}

#[test]
fn opt_in_region_queues_focus_and_editor_can_refocus() {
    let mut session = Session::with_focus_enabled(true);
    session.note_regions_for_test(&[serde_json::json!({"coordinate": [3, -4, 5]})]);
    assert!(session.streamer_seen);
    assert_eq!(session.focus_position, Some([224.0, -224.0, 352.0]));
    assert_eq!(session.focus_sent, 1);
    let [Outbound::Reply(REPLICATION_APPLICATION, REPLICATION_CHANNEL, payload)] = session.outbound.as_slice() else { panic!("one focus packet"); };
    assert_eq!(&payload[..2], &[131, 26]);
    assert_eq!(payload[6], 1);
    for (index, expected) in [224.0f32, -224.0, 352.0].iter().enumerate() {
        let start = 7 + 4 * index;
        assert_eq!(f32::from_le_bytes(payload[start..start + 4].try_into().unwrap()), *expected);
    }
    assert!(!session.refocus(Some([224.0, -224.0, 352.0])));
    assert!(session.refocus(Some([320.0, -224.0, 352.0])));
    assert_eq!(session.focus_sent, 2);
    assert_eq!(session.outbound.len(), 2);
}
