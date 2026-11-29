//! Bounded conversion of a received OnClientEvent argument tuple into the
//! engine's existing cross-VM values. Delivery and startup queuing are
//! separate; unsupported values fail the whole call rather than becoming nil.

use std::collections::HashSet;

use glam::{Vec2, Vec3};
use rbx_dom_weak::types::Ref;
use rustudio_core::math::Xform;
use rustudio_engine::ltypes::{LUDim, LUDim2};
use rustudio_engine::runtime::Xfer;
use serde_json::Value;

const MAX_ARGS: usize = 256;
const MAX_ITEMS: usize = 10_000;
const MAX_BYTES: usize = 65_536;
const MAX_DEPTH: usize = 16;

type Result<T> = std::result::Result<T, &'static str>;

/// Read the wire descriptor's one ValueArray argument. Its elements are the
/// call's arguments; an array *inside* it remains one Lua table.
pub(crate) fn arguments(value: &Value, resolve: &dyn Fn(&str) -> Option<Ref>) -> Result<Vec<Xfer>> {
    let outer = value.as_array().filter(|a| a.len() == 1).ok_or("invalid remote tuple")?;
    let tuple = outer[0].as_array().ok_or("invalid remote tuple")?;
    if tuple.len() > MAX_ARGS { return Err("too many remote arguments"); }
    check_budget(value)?;
    tuple.iter().map(|v| convert(v, resolve, 0)).collect()
}

fn check_budget(value: &Value) -> Result<()> {
    let mut stack = vec![(value, 0usize)];
    let (mut items, mut bytes) = (0usize, 0usize);
    while let Some((v, depth)) = stack.pop() {
        items += 1;
        if items > MAX_ITEMS || depth > MAX_DEPTH * 3 + 4 { return Err("remote nesting or item limit exceeded"); }
        match v {
            Value::String(s) => bytes = bytes.saturating_add(s.len()),
            Value::Array(a) => stack.extend(a.iter().map(|v| (v, depth + 1))),
            Value::Object(o) => {
                bytes = bytes.saturating_add(o.keys().map(String::len).sum::<usize>());
                stack.extend(o.values().map(|v| (v, depth + 1)));
            }
            _ => bytes = bytes.saturating_add(8),
        }
        if bytes > MAX_BYTES * 2 { return Err("remote byte limit exceeded"); }
    }
    Ok(())
}

fn hex(value: &Value) -> Result<Vec<u8>> {
    let s = value.as_str().ok_or("invalid remote bytes")?;
    if s.len() % 2 != 0 || s.len() > MAX_BYTES * 2 { return Err("invalid remote bytes"); }
    s.as_bytes().chunks_exact(2).map(|c| {
        let digit = |b: u8| match b {
            b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10), _ => None,
        };
        Ok((digit(c[0]).ok_or("invalid remote bytes")? << 4) | digit(c[1]).ok_or("invalid remote bytes")?)
    }).collect()
}

fn components(value: &Value, n: usize) -> Result<Vec<f32>> {
    let a = value.as_array().filter(|a| a.len() == n).ok_or("invalid remote datatype")?;
    a.iter().map(|v| {
        let x = v.as_f64().filter(|x| x.is_finite()).ok_or("invalid remote number")? as f32;
        if x.is_finite() { Ok(x) } else { Err("remote number out of range") }
    }).collect()
}

fn udim(value: &Value) -> Result<LUDim> {
    let a = value.get("$udim").and_then(Value::as_array).filter(|a| a.len() == 2).ok_or("invalid remote UDim")?;
    let scale = components(&Value::Array(vec![a[0].clone()]), 1)?[0];
    let offset = a[1].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("invalid remote UDim offset")?;
    Ok(LUDim { scale, offset })
}

fn convert(value: &Value, resolve: &dyn Fn(&str) -> Option<Ref>, depth: usize) -> Result<Xfer> {
    if depth > MAX_DEPTH { return Err("remote nesting limit exceeded"); }
    if value.get("$remote_variant").is_some() {
        if value.as_object().is_none_or(|o| o.len() != 1) { return Err("invalid typed remote value"); }
        let normalized = rustudio_join::normalize_remote_variant(value, depth).map_err(|_| "invalid typed remote value")?;
        return convert(&normalized, resolve, depth + 1);
    }
    match value {
        Value::Null => return Ok(Xfer::Nil),
        Value::Bool(b) => return Ok(Xfer::Bool(*b)),
        Value::Number(n) => return n.as_f64().filter(|x| x.is_finite()).map(Xfer::Num).ok_or("invalid remote number"),
        Value::String(s) => return Ok(Xfer::Str(s.as_bytes().to_vec())),
        _ => {}
    }
    let o = value.as_object().filter(|o| o.len() == 1).ok_or("unsupported remote value")?;
    let (tag, data) = o.iter().next().ok_or("unsupported remote value")?;
    match tag.as_str() {
        "$ref" => match data {
            Value::Null => Ok(Xfer::Nil),
            Value::String(id) => Ok(resolve(id).map_or(Xfer::Nil, Xfer::Inst)),
            _ => Err("invalid remote reference"),
        },
        "$bytes_hex" => Ok(Xfer::Str(hex(data)?)),
        "$buffer_hex" => Ok(Xfer::Buffer(hex(data)?)),
        "$remote_array" => {
            let items = data.as_array().ok_or("invalid remote array")?;
            let mut result = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                result.push((Xfer::Num((i + 1) as f64), convert(item, resolve, depth + 1)?));
            }
            Ok(Xfer::Table(result))
        }
        "$remote_map" => {
            let items = data.as_array().ok_or("invalid remote dictionary")?;
            let mut result = Vec::with_capacity(items.len());
            let mut keys = HashSet::new();
            for item in items {
                let pair = item.as_array().filter(|a| a.len() == 2).ok_or("invalid remote dictionary")?;
                let key = match &pair[0] {
                    Value::String(s) => s.as_bytes().to_vec(),
                    Value::Object(o) if o.len() == 1 && o.contains_key("$bytes_hex") => hex(&o["$bytes_hex"])?,
                    _ => return Err("invalid remote dictionary key"),
                };
                if !keys.insert(key.clone()) { return Err("duplicate remote dictionary key"); }
                result.push((Xfer::Str(key), convert(&pair[1], resolve, depth + 1)?));
            }
            Ok(Xfer::Table(result))
        }
        "$vector3" => { let v = components(data, 3)?; Ok(Xfer::V3(Vec3::new(v[0], v[1], v[2]))) }
        "$vector2" => { let v = components(data, 2)?; Ok(Xfer::V2(Vec2::new(v[0], v[1]))) }
        "$color3" => { let v = components(data, 3)?; Ok(Xfer::C3([v[0], v[1], v[2]])) }
        "$udim" => Ok(Xfer::UDim(udim(value)?)),
        "$udim2" => {
            let a = data.as_array().filter(|a| a.len() == 2).ok_or("invalid remote UDim2")?;
            Ok(Xfer::UDim2(LUDim2 { x: udim(&a[0])?, y: udim(&a[1])? }))
        }
        "$brickcolor" => {
            let n = data.as_u64().and_then(|v| u16::try_from(v).ok()).ok_or("invalid remote BrickColor")?;
            let color = rbx_dom_weak::types::BrickColor::from_number(n).ok_or("invalid remote BrickColor")?;
            Ok(Xfer::Brick(color))
        }
        "$cframe" => {
            if !data.get("rotation").is_some_and(Value::is_array) { return Err("invalid remote CFrame"); }
            components(&data["position"], 3)?;
            components(&data["rotation"], 9)?;
            let frame = rustudio_live::cframe::frame(data).ok_or("invalid remote CFrame")?;
            Ok(Xfer::CF(Xform::from_cframe(&frame)))
        }
        _ => Err("unsupported remote datatype"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn raw_tuple_preserves_nested_table_binary_and_instance() {
        let instance = Ref::new();
        let args = json!([[{"$remote_variant":{"type":12,"value":2.5}},
            {"$remote_variant":{"type":30,"value":[{"$remote_variant":{"type":9,"value":true}}]}},
            {"$remote_variant":{"type":28,"value":{"$ref":"1:9"}}},
            {"$remote_variant":{"type":2,"value":{"$bytes_hex":"00ff"}}}]]);
        let values = arguments(&args, &|id| (id == "1:9").then_some(instance)).unwrap();
        assert!(matches!(values[0], Xfer::Num(n) if n == 2.5));
        assert!(matches!(&values[1], Xfer::Table(t) if matches!((&t[0].0, &t[0].1), (Xfer::Num(n), Xfer::Bool(true)) if *n == 1.0)));
        assert!(matches!(values[2], Xfer::Inst(r) if r == instance));
        assert!(matches!(&values[3], Xfer::Str(s) if s == &[0, 255]));
    }

    #[test]
    fn refuses_unsupported_and_malformed_values_without_shifting_arguments() {
        let resolve = |_: &str| None;
        assert!(arguments(&json!([[1, {"$unknown":2}, 3]]), &resolve).is_err());
        assert!(arguments(&json!([[{"$bytes_hex":"xz"}]]), &resolve).is_err());
        assert!(arguments(&json!([[{"$remote_map":[["x",1],["x",2]]}]]), &resolve).is_err());
        assert!(arguments(&json!([vec![0; MAX_ARGS + 1]]), &resolve).is_err());
        assert!(arguments(&json!([["x".repeat(MAX_BYTES * 2 + 1)]]), &resolve).is_err());
    }

    #[test]
    fn missing_instance_becomes_nil_and_vectors_keep_their_type() {
        let values = arguments(&json!([[{"$ref":"gone"},{"$vector3":[1,2,3]}]]), &|_| None).unwrap();
        assert!(matches!(values[0], Xfer::Nil));
        assert!(matches!(values[1], Xfer::V3(v) if v == Vec3::new(1.0, 2.0, 3.0)));
    }
}
