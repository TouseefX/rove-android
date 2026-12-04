//! Experimental luaur port of the engine's native Vector3 host binding.
//!
//! This installs into a supplied luaur VM; it does not change the game VM.
//! Parity with `ltypes::install_vector3` and `dtmeta` is incomplete, notably
//! exact error/stack formatting and `FromNormalId`/`FromAxis` enum handling.

use glam::Vec3;
use luaur_rt::{Error, Lua, Result, Table, Value, Vector, Variadic};

fn vec3(v: Vector) -> Vec3 { Vec3::new(v.x(), v.y(), v.z()) }
fn vector(v: Vec3) -> Vector { Vector::new(v.x, v.y, v.z) }

/// Install Vector3 on one VM. The game still constructs its mlua runtime;
/// this separate binding is a step towards a real luaur host, not a selector.
#[allow(dead_code)]
pub(crate) fn install(lua: &Lua) -> Result<()> {
    let methods = lua.create_table();
    methods.set("Dot", lua.create_function(|_, (a, b): (Vector, Vector)| Ok(vec3(a).dot(vec3(b)) as f64))?)?;
    methods.set("Cross", lua.create_function(|_, (a, b): (Vector, Vector)| Ok(vector(vec3(a).cross(vec3(b)))))?)?;
    for name in ["Lerp", "lerp"] {
        methods.set(name, lua.create_function(|_, (a, b, t): (Vector, Vector, f32)| Ok(vector(vec3(a).lerp(vec3(b), t))))?)?;
    }
    methods.set("Abs", lua.create_function(|_, a: Vector| Ok(vector(vec3(a).abs())))?)?;
    methods.set("Floor", lua.create_function(|_, a: Vector| Ok(vector(vec3(a).floor())))?)?;
    methods.set("Ceil", lua.create_function(|_, a: Vector| Ok(vector(vec3(a).ceil())))?)?;
    methods.set("Sign", lua.create_function(|_, a: Vector| Ok(vector(vec3(a).map(|x| if x == 0.0 { 0.0 } else { x.signum() }))))?)?;
    for (name, maximum) in [("Min", false), ("Max", true)] {
        methods.set(name, lua.create_function(move |_, (a, values): (Vector, Variadic<Vector>)| {
            let mut out = vec3(a);
            for other in values {
                let other = vec3(other);
                for i in 0..3 {
                    let keep = if maximum { other[i] < out[i] } else { other[i] > out[i] };
                    if !keep { out[i] = other[i]; }
                }
            }
            Ok(vector(out))
        })?)?;
    }
    methods.set("Angle", lua.create_function(|lua, (a, values): (Vector, Variadic<Value>)| {
        use luaur_rt::FromLua;
        let other = values.first().cloned().ok_or_else(|| Error::runtime("Vector3.Angle expects another vector"))?;
        // Use the VM's conversion so an explicit nil axis is rejected too.
        let b = Vector::from_lua(other, lua)?;
        let axis = values.get(1).cloned().map(|v| Vector::from_lua(v, lua)).transpose()?;
        let cross = vec3(a).cross(vec3(b));
        let mut angle = (cross.length() as f64).atan2(vec3(a).dot(vec3(b)) as f64) as f32;
        if axis.is_some_and(|axis| cross.dot(vec3(axis)) < 0.0) { angle = -angle; }
        Ok(angle as f64)
    })?)?;
    methods.set("FuzzyEq", lua.create_function(|lua, (a, b, eps): (Vector, Vector, Value)| {
        let eps = lua.coerce_number(eps)?.unwrap_or(1e-5).abs() as f32;
        let (a, b) = (vec3(a), vec3(b));
        Ok((0..3).all(|i| a[i] == b[i] || (a[i] - b[i]).abs() <= eps * (1.0 + a[i].abs())))
    })?)?;

    // Keep the methods inside the VM registry, not in a Rust callback capture:
    // a captured luaur Table holds the VM alive and would create a reference cycle.
    lua.set_named_registry_value("rustudio.luaur.vector3.methods", methods)?;
    let mt = lua.create_table();
    mt.set("__type", "Vector3")?;
    mt.set("__metatable", "The metatable is locked")?;
    mt.set("__index", lua.create_function(|lua, (v, key): (Vector, String)| -> Result<Value> {
        let p = vec3(v);
        let result = match key.as_str() {
            "X" | "x" => Value::Number(p.x as f64),
            "Y" | "y" => Value::Number(p.y as f64),
            "Z" | "z" => Value::Number(p.z as f64),
            "Magnitude" | "magnitude" => Value::Number(p.length() as f64),
            "Unit" | "unit" => Value::Vector(vector(if p == Vec3::ZERO { Vec3::splat(f32::NAN) } else { p / p.length() })),
            _ => {
                let methods: Table = lua.named_registry_value("rustudio.luaur.vector3.methods")?;
                let method: Value = methods.raw_get(key.as_str())?;
                if matches!(method, Value::Nil) { return Err(Error::runtime(format!("{key} is not a valid member of Vector3"))); }
                method
            }
        };
        Ok(result)
    })?)?;
    mt.set("__newindex", lua.create_function(|_, (_v, key, _value): (Vector, String, Value)| -> Result<()> {
        Err(Error::runtime(format!("{key} member of Vector3 is read-only and cannot be assigned to")))
    })?)?;
    lua.set_type_metatable::<Vector>(Some(mt));

    let library = lua.create_table();
    library.set("new", lua.create_function(|_, args: Variadic<Value>| {
        fn component(value: Option<&Value>) -> f32 {
            match value { Some(Value::Integer(v)) => *v as f32, Some(Value::Number(v)) => *v as f32, _ => 0.0 }
        }
        Ok(Vector::new(component(args.first()), component(args.get(1)), component(args.get(2))))
    })?)?;
    for (name, value) in [("zero", Vec3::ZERO), ("one", Vec3::ONE), ("xAxis", Vec3::X), ("yAxis", Vec3::Y), ("zAxis", Vec3::Z)] {
        library.set(name, vector(value))?;
    }
    lua.globals().set("Vector3", library)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_luaur_executes_vector3_host_bindings() {
        let lua = Lua::new();
        install(&lua).unwrap();
        let result: (String, String, f64, f64, f64, f64, bool, bool) = lua.load(r#"
            local a = Vector3.new(3, 4, 0)
            local b = Vector3.new(0, 0, 2)
            local cross = a:Cross(b)
            return type(a), typeof(a), a.Magnitude, a:Dot(b), cross.X, cross.Y,
                a:Lerp(Vector3.zero, 0.5).X == 1.5,
                Vector3.zero.Unit.X ~= Vector3.zero.Unit.X
        "#).eval().unwrap();
        assert_eq!(result, ("vector".into(), "Vector3".into(), 5.0, 0.0, 8.0, -6.0, true, true));
    }

    #[test]
    fn vector3_bounds_methods_readonly_and_vm_isolation() {
        let lua = Lua::new();
        install(&lua).unwrap();
        let result: (f64, f64, bool, bool, String) = lua.load(r#"
            local a = Vector3.new(1, 2, 3)
            local ok = pcall(function() a.X = 9 end)
            return a:Min(Vector3.zero, Vector3.new(-2, 7, 0)).X,
                a:Max(Vector3.one, Vector3.new(8, 1, 0)).X,
                not ok, a:FuzzyEq(Vector3.new(1, 2, 3)), getmetatable(a)
        "#).eval().unwrap();
        assert_eq!(result, (-2.0, 8.0, true, true, "The metatable is locked".into()));
        let fresh = Lua::new();
        assert!(matches!(fresh.globals().get::<Value>("Vector3").unwrap(), Value::Nil));
    }
    #[test]
    fn vector_binding_does_not_pin_the_vm() {
        let weak = {
            let lua = Lua::new();
            install(&lua).unwrap();
            let _: f64 = lua.load("return Vector3.new(3, 4, 0).Magnitude").eval().unwrap();
            lua.weak()
        };
        assert!(weak.try_upgrade().is_none(), "Vector3 callbacks leaked the VM");
    }

}
