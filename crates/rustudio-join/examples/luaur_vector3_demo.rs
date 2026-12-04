//! A small, explicitly isolated luaur host demo, not the game runtime.
#[path = "../../rustudio-engine/src/luaur_vector3.rs"]
mod luaur_vector3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lua = luaur_rt::Lua::new();
    luaur_vector3::install(&lua)?;
    let (kind, length, dot, x, y): (String, f64, f64, f64, f64) = lua.load(r#"
        local a = Vector3.new(3, 4, 0)
        local b = Vector3.new(0, 0, 2)
        local cross = a:Cross(b)
        return typeof(a), a.Magnitude, a:Dot(b), cross.X, cross.Y
    "#).eval()?;
    println!("luaur isolated host: typeof={kind}, magnitude={length}, dot={dot}, cross=({x}, {y}, 0)");
    println!("This demo does not run the game; its game VM is still mlua.");
    Ok(())
}
