//! Every `$cframe` object shape rove emits, read as a 3×4 row-major frame.
//!
//! Transcribed from `rustudio-live`'s `cframe` module, which is itself
//! rove's reader (`rove/client-core/src/rpc.rs` selector table +
//! `unpack_quaternion`, `runtime_delta.rs` normalization): the fully
//! decoded `{"position": […], "rotation": [9 numbers]}`, the compact
//! basis selector (`rotation_id` 1..=36), selector 0 with a packed
//! quaternion (`packed_rotation`), type 51's small numeric `rotation`
//! selector (whose table depends on the property — `ReplicationPV` uses
//! rove's PAIRS space where 1 is identity, every other CFrame property
//! uses the `rotation_id` space where 2 is identity), the packed
//! quaternion written inline as a hex `rotation` string, a seven-number
//! rotation (replication type 57 selector 31: "no rotation", identity),
//! and a bare `{"position": …}` (identity at that position).
//!
//! The output is the bridge's plain-data frame: rows of the rotation
//! matrix with the translation in the fourth column. An invalid
//! selector/quaternion is `None` — a fault to count, never an identity
//! to invent.

use serde_json::Value as J;

/// The six axis directions a selector's basis is built from, in rove's
/// order: +X, +Y, +Z, −X, −Y, −Z.
const AXES: [[f64; 3]; 6] = [
    [1., 0., 0.],
    [0., 1., 0.],
    [0., 0., 1.],
    [-1., 0., 0.],
    [0., -1., 0.],
    [0., 0., -1.],
];

/// The rotation matrix a basis selector names, row-major: `None` outside
/// `1..=36` and for a non-perpendicular axis pair.
pub fn selector_matrix(selector: usize) -> Option<[f64; 9]> {
    if !(1..=36).contains(&selector) {
        return None;
    }
    let code = selector - 1;
    let first = AXES[code / 6];
    let second = AXES[code % 6];
    let dot: f64 = (0..3).map(|i| first[i] * second[i]).sum();
    if dot != 0.0 {
        return None;
    }
    let cross = [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ];
    let mut out = [0.0f64; 9];
    for r in 0..3 {
        out[r * 3] = first[r];
        out[r * 3 + 1] = second[r];
        out[r * 3 + 2] = cross[r];
    }
    Some(out)
}

/// The rotation matrix a **ReplicationPV** compact selector names
/// (`1..=24` through rove's PAIRS table of perpendicular axis codes,
/// where **1 is identity** — a different numbering from
/// [`selector_matrix`]'s, where 2 is identity).
pub fn pv_selector_matrix(selector: usize) -> Option<[f64; 9]> {
    // The perpendicular basis codes, in rove's order.
    const PAIRS: [usize; 25] = [
        0, 1, 2, 4, 5, 6, 8, 9, 11, 12, 13, 15, 16, 19, 20, 22, 23, 24, 26, 27, 29, 30, 31, 33, 34,
    ];
    if !(1..=24).contains(&selector) {
        return None;
    }
    selector_matrix(PAIRS[selector] + 1)
}

/// The rotation matrix from the compact wire's six packed bytes,
/// row-major: one quaternion component omitted (the largest, sign
/// folded in), three carried as 15-bit signed ratios of √½.
pub fn unpack_rotation(bytes: &[u8]) -> Option<[f64; 9]> {
    if bytes.len() != 6 {
        return None;
    }
    let first = u16::from_le_bytes([bytes[0], bytes[1]]) as u32;
    let second = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
    let omitted = (second >> 30) as usize;
    if omitted > 3 {
        return None;
    }
    let packed = [first & 0x7fff, (second >> 15) & 0x7fff, second & 0x7fff];
    let components = [[1usize, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]][omitted];
    let mut values = [0.0f32; 4];
    for (index, packed) in components.into_iter().zip(packed) {
        let signed = if packed & 0x4000 != 0 {
            (packed as i32) - 0x8000
        } else {
            packed as i32
        };
        values[index] = (signed as f32 / 16383.0) * std::f32::consts::FRAC_1_SQRT_2;
    }
    values[omitted] = (1.0 - values.iter().map(|value| value * value).sum::<f32>())
        .max(0.0)
        .sqrt();
    let norm = values.iter().map(|value| value * value).sum::<f32>().sqrt();
    if !norm.is_finite() || norm <= 0.0 {
        return None;
    }
    for value in &mut values {
        *value /= norm;
    }
    let [x, y, z, w] = values.map(f64::from);
    Some([
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - z * w),
        2.0 * (x * z + y * w),
        2.0 * (x * y + z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - x * w),
        2.0 * (x * z - y * w),
        2.0 * (y * z + x * w),
        1.0 - 2.0 * (x * x + y * y),
    ])
}

/// Reads a frame object as a 3×4 row-major `[f32; 12]`: rotation rows
/// with the position in the fourth column. `property` selects the
/// numeric-selector table ([`pv_selector_matrix`] for `ReplicationPV`,
/// [`selector_matrix`] otherwise). `None` when there is no usable
/// position or an invalid rotation is present.
pub fn frame12(v: &J, property: Option<&str>) -> Option<[f32; 12]> {
    let position = position(v.get("position")?)?;
    let rotation = rotation_of(v, property)?;
    let f = |x: f64| x as f32;
    Some([
        f(rotation[0]),
        f(rotation[1]),
        f(rotation[2]),
        f(position[0]),
        f(rotation[3]),
        f(rotation[4]),
        f(rotation[5]),
        f(position[1]),
        f(rotation[6]),
        f(rotation[7]),
        f(rotation[8]),
        f(position[2]),
    ])
}

fn position(v: &J) -> Option<[f64; 3]> {
    let a = v.as_array().filter(|a| a.len() == 3)?;
    let mut out = [0.0f64; 3];
    for (slot, x) in out.iter_mut().zip(a) {
        *slot = x.as_f64()?;
    }
    Some(out)
}

fn nine(v: &J) -> Option<[f64; 9]> {
    let a = v.as_array().filter(|a| a.len() == 9)?;
    let mut out = [0.0f64; 9];
    for (slot, x) in out.iter_mut().zip(a) {
        *slot = x.as_f64()?;
    }
    Some(out)
}

/// The row-major basis of a frame object, whichever spelling it uses.
fn rotation_of(v: &J, property: Option<&str>) -> Option<[f64; 9]> {
    // 1. The decoded form: nine numbers. (Seven numbers — replication
    //    type 57 selector 31 — carry no basis and fall through to
    //    identity below, as in rove's reader.)
    if let Some(m) = v.get("rotation").and_then(nine) {
        return Some(m);
    }
    // 2. A basis selector, under either name rove writes.
    let selector = v
        .get("rotation_id")
        .or_else(|| v.get("rotation_selector"))
        .and_then(J::as_u64);
    if let Some(selector) = selector {
        if selector != 0 {
            return selector_matrix(selector as usize);
        }
        // 3. Selector 0: the packed quaternion.
        let packed = v.get("packed_rotation").and_then(J::as_str)?;
        return crate::hex_bytes(packed)
            .as_deref()
            .and_then(unpack_rotation);
    }
    // 4. The `rotation` key's compact spellings.
    if let Some(rotation) = v.get("rotation") {
        if let Some(packed) = rotation.as_str() {
            // An unusable quaternion is a fault, not an identity.
            return crate::hex_bytes(packed)
                .as_deref()
                .and_then(unpack_rotation);
        }
        if let Some(selector) = rotation.as_u64() {
            if selector == 0 || selector == 128 {
                return v
                    .get("packed_rotation")
                    .and_then(J::as_str)
                    .and_then(crate::hex_bytes)
                    .as_deref()
                    .and_then(unpack_rotation)
                    .or_else(identity);
            }
            return if property == Some("ReplicationPV") {
                pv_selector_matrix(selector as usize)
            } else {
                selector_matrix(selector as usize)
            };
        }
        if let Some(array) = rotation.as_array() {
            return if array.len() == 7 {
                identity()
            } else {
                None
            };
        }
    }
    // 5. A position-only frame (and the seven-number rotation): identity.
    identity()
}

fn identity() -> Option<[f64; 9]> {
    Some([1., 0., 0., 0., 1., 0., 0., 0., 1.])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const IDENTITY12: [f32; 12] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0,
    ];

    #[test]
    fn selector_two_is_the_identity() {
        let frame = frame12(
            &json!({"position": [1, 2, 3], "rotation_id": 2}),
            None,
        )
        .expect("selector 2 decodes");
        assert_eq!(
            frame,
            [
                1.0, 0.0, 0.0, 1.0, //
                0.0, 1.0, 0.0, 2.0, //
                0.0, 0.0, 1.0, 3.0,
            ]
        );
    }

    #[test]
    fn selector_three_matches_roves_matrix_row_major() {
        // Hand-checked against rove's table (code 2: +X × +Z basis):
        // rows are [first, second, cross] per component.
        let frame = frame12(
            &json!({"position": [4, 5, 6], "rotation_id": 3}),
            None,
        )
        .expect("selector 3 decodes");
        assert_eq!(
            frame,
            [
                1.0, 0.0, 0.0, 4.0, //
                0.0, 0.0, -1.0, 5.0, //
                0.0, 1.0, 0.0, 6.0,
            ]
        );
        assert_eq!(
            selector_matrix(3),
            Some([1., 0., 0., 0., 0., -1., 0., 1., 0.])
        );
    }

    #[test]
    fn packed_identity_quaternion_decodes_to_identity() {
        // q = (0,0,0,1): w omitted (index 3), the rest packed as zero.
        let frame = frame12(
            &json!({
                "position": [1, 2, 3],
                "rotation_id": 0,
                "packed_rotation": "0000000000c0"
            }),
            None,
        )
        .expect("packed identity decodes");
        assert_eq!(
            frame,
            [
                1.0, 0.0, 0.0, 1.0, //
                0.0, 1.0, 0.0, 2.0, //
                0.0, 0.0, 1.0, 3.0,
            ]
        );
        // The same bytes inline as a hex `rotation` string.
        let inline = frame12(
            &json!({"position": [1, 2, 3], "rotation": "0000000000c0"}),
            None,
        )
        .expect("inline packed identity decodes");
        assert_eq!(inline, frame);
    }

    #[test]
    fn position_only_and_seven_number_frames_are_identity() {
        let frame = frame12(&json!({"position": [4, 5, 6]}), None).expect("position only");
        assert_eq!(frame[3], 4.0);
        assert_eq!(frame[7], 5.0);
        assert_eq!(frame[11], 6.0);
        let seven = frame12(
            &json!({"position": [4, 5, 6], "rotation": [1, 2, 3, 4, 5, 6, 7]}),
            None,
        )
        .expect("seven-number rotation keeps its position");
        assert_eq!(seven[3], 4.0);
        assert_eq!(&seven[0..3], &IDENTITY12[0..3]);
        assert_eq!(&seven[4..7], &IDENTITY12[4..7]);
    }

    #[test]
    fn nine_number_rotation_passes_through_verbatim() {
        let frame = frame12(
            &json!({
                "position": [0, 0, 0],
                "rotation": [1, 2, 3, 4, 5, 6, 7, 8, 9]
            }),
            None,
        )
        .expect("nine numbers decode");
        assert_eq!(
            frame,
            [
                1.0, 2.0, 3.0, 0.0, //
                4.0, 5.0, 6.0, 0.0, //
                7.0, 8.0, 9.0, 0.0,
            ]
        );
    }

    #[test]
    fn replication_pv_numbers_use_the_pairs_table() {
        // `rotation: 1` is identity in ReplicationPV's PAIRS space…
        let pv = frame12(
            &json!({"position": [0, 0, 0], "rotation": 1}),
            Some("ReplicationPV"),
        )
        .expect("pv selector 1 decodes");
        assert_eq!(pv, IDENTITY12);
        // …and invalid in the rotation_id space (parallel axes).
        assert_eq!(
            frame12(
                &json!({"position": [0, 0, 0], "rotation": 1}),
                None
            ),
            None
        );
        // `rotation: 2` separates the tables the other way: identity in
        // rotation_id space, selector 3's matrix in PAIRS space.
        let plain = frame12(&json!({"position": [0, 0, 0], "rotation": 2}), None)
            .expect("selector 2 decodes");
        assert_eq!(plain, IDENTITY12);
        let pv2 = frame12(
            &json!({"position": [0, 0, 0], "rotation": 2}),
            Some("ReplicationPV"),
        )
        .expect("pv selector 2 decodes");
        assert_eq!(
            pv2,
            [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 0.0, -1.0, 0.0, //
                0.0, 1.0, 0.0, 0.0,
            ]
        );
    }

    #[test]
    fn invalid_frames_are_refused_not_invented() {
        assert_eq!(
            frame12(&json!({"position": [0, 0, 0], "rotation_id": 99}), None),
            None
        );
        assert_eq!(frame12(&json!({"rotation_id": 2}), None), None, "no position");
        assert_eq!(
            frame12(&json!({"position": [0, 0, 0], "rotation": "zz"}), None),
            None
        );
    }
}
