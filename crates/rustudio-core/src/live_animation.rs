//! Live Animator slot values from rove's decoded wire protocol.
//!
//! These binary payloads deliberately retain the network field order, which
//! differs from Studio Play's private slot representation. The reference-step
//! values are preserved, not interpreted as local track seconds.
use rbx_dom_weak::types::{BinaryString, Variant};
use serde_json::Value;

pub const SLOTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field { Id, PlayState, Metadata, Weight }

pub fn field(name: &str) -> Option<(Field, usize)> {
    for (prefix, field) in [("AnimationId", Field::Id), ("AnimTrackPlayState", Field::PlayState),
        ("AnimTrackMetadata", Field::Metadata), ("AnimTrackWeight", Field::Weight)] {
        if let Some(suffix) = name.strip_prefix(prefix) {
            let slot = suffix.parse::<usize>().ok()?;
            // No leading zero aliases: only the actual numbered wire fields.
            if slot < SLOTS && suffix == slot.to_string() { return Some((field, slot)); }
            return None;
        }
    }
    None
}

fn finite_f32(v: Option<&Value>) -> Option<f32> {
    let x = v?.as_f64()?;
    let f = x as f32;
    (x.is_finite() && f.is_finite()).then_some(f)
}
fn finite_f64(v: Option<&Value>) -> Option<f64> {
    v?.as_f64().filter(|x| x.is_finite())
}

/// Validate and retain the distinct live wire shape. Only called on Animator
/// slot fields, not arbitrary properties or client-origin writes.
pub fn convert(field: Field, value: &Value) -> Result<Variant, String> {
    let invalid = || format!("invalid live animation {field:?}");
    if field == Field::Id {
        let id = if value.is_null() { String::new() }
        else if let Some(n) = value.as_i64() {
            if n < 0 { return Err(invalid()); }
            if n == 0 { String::new() } else { format!("rbxassetid://{n}") }
        } else if let Some(s) = value.as_str() {
            if s.is_empty() || s == "0" { String::new() }
            else if s.bytes().all(|b| b.is_ascii_digit()) { format!("rbxassetid://{s}") }
            else if s.strip_prefix("rbxassetid://").is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())) { s.to_string() }
            else { return Err(invalid()); }
        } else { return Err(invalid()); };
        return Ok(Variant::String(id));
    }
    let mut bytes = Vec::new();
    match field {
        Field::PlayState => {
            let v = value.get("anim_track_play_state").and_then(Value::as_object).ok_or_else(invalid)?;
            let playing = v.get("playing").and_then(Value::as_bool).ok_or_else(invalid)?;
            let speed = finite_f32(v.get("playback_speed")).ok_or_else(invalid)?;
            let step = finite_f64(v.get("ref_step_id_for_time_position")).ok_or_else(invalid)?;
            bytes.push(u8::from(playing)); bytes.extend_from_slice(&speed.to_le_bytes()); bytes.extend_from_slice(&step.to_le_bytes());
        }
        Field::Metadata => {
            let v = value.get("anim_track_metadata").and_then(Value::as_object).ok_or_else(invalid)?;
            let looped = v.get("looped").and_then(Value::as_bool).ok_or_else(invalid)?;
            let priority = v.get("priority").and_then(Value::as_i64).and_then(|n| i16::try_from(n).ok()).ok_or_else(invalid)?;
            bytes.push(u8::from(looped)); bytes.extend_from_slice(&priority.to_le_bytes());
        }
        Field::Weight => {
            let v = value.get("anim_track_weight").and_then(Value::as_object).ok_or_else(invalid)?;
            let weight = finite_f32(v.get("weight_target")).ok_or_else(invalid)?;
            let fade = finite_f32(v.get("weighted_fade_time")).ok_or_else(invalid)?;
            let step = finite_f64(v.get("ref_step_id_for_weight")).ok_or_else(invalid)?;
            bytes.extend_from_slice(&weight.to_le_bytes()); bytes.extend_from_slice(&fade.to_le_bytes()); bytes.extend_from_slice(&step.to_le_bytes());
        }
        Field::Id => unreachable!(),
    }
    Ok(Variant::BinaryString(BinaryString::from(bytes)))
}
