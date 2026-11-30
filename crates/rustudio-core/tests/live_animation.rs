use rbx_dom_weak::types::Variant;
use rustudio_core::live_animation::{convert, field, Field};
use serde_json::json;

#[test]
fn live_animation_preserves_wire_order_and_rejects_wrong_values() {
    assert_eq!(field("AnimationId0"), Some((Field::Id, 0)));
    assert_eq!(field("AnimTrackPlayState15"), Some((Field::PlayState, 15)));
    assert_eq!(field("AnimTrackPlayState16"), None);
    assert_eq!(field("AnimationId00"), None);
    assert_eq!(convert(Field::Id, &json!(12345)).unwrap(), Variant::String("rbxassetid://12345".into()));
    assert_eq!(convert(Field::Id, &json!(0)).unwrap(), Variant::String(String::new()));
    assert!(convert(Field::Id, &json!(-1)).is_err());
    assert!(convert(Field::Id, &json!("https://example.com/asset")).is_err());
    let ps = convert(Field::PlayState, &json!({"anim_track_play_state":{"playing":true,"playback_speed":1.5,"ref_step_id_for_time_position":42.25}})).unwrap();
    let Variant::BinaryString(ps) = ps else { panic!("wire play state") };
    let ps: &[u8] = ps.as_ref();
    assert_eq!(ps.len(), 13);
    assert_eq!(ps[0], 1);
    assert_eq!(f32::from_le_bytes(ps[1..5].try_into().unwrap()), 1.5);
    assert_eq!(f64::from_le_bytes(ps[5..13].try_into().unwrap()), 42.25);
    let md = convert(Field::Metadata, &json!({"anim_track_metadata":{"looped":true,"priority":-2}})).unwrap();
    let Variant::BinaryString(md) = md else { panic!("wire metadata") };
    let md: &[u8] = md.as_ref();
    assert_eq!(md, &[1, 254, 255]);
    let wt = convert(Field::Weight, &json!({"anim_track_weight":{"weight_target":0.75,"weighted_fade_time":2.0,"ref_step_id_for_weight":11.5}})).unwrap();
    let Variant::BinaryString(wt) = wt else { panic!("wire weight") };
    let wt: &[u8] = wt.as_ref();
    assert_eq!(f32::from_le_bytes(wt[0..4].try_into().unwrap()), 0.75);
    assert_eq!(f32::from_le_bytes(wt[4..8].try_into().unwrap()), 2.0);
    assert_eq!(f64::from_le_bytes(wt[8..16].try_into().unwrap()), 11.5);
    assert!(convert(Field::PlayState, &json!({"anim_track_play_state":{"playing":true,"playback_speed":1.0}})).is_err());
}
