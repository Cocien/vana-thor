//! Render overrides for mods (docs/lua-mods.md 4.11): how an entity draws (hidden, name, name colour, alpha, tint,
//! size) and the camera's distance. Looks last while the mod is loaded; the newest mod's wins per entity.

use super::super::photo;
use super::api::world;
use mlua::{Lua, Table, Value};

/// One entity's drawn look as a mod set it.
#[derive(Clone, Default)]
pub(in crate::client) struct Look {
    pub hidden: bool,
    pub name: Option<String>,
    /// RGBA, 0..255.
    pub name_colour: Option<[u8; 4]>,
    /// 0..1, at most the model's.
    pub alpha: Option<f32>,
    /// RGB multipliers.
    pub tint: Option<[f32; 3]>,
    pub scale: Option<f32>,
}

impl Look {
    /// The plate's colour as the game's (ARGB, 0x80 = 1.0).
    pub fn plate_tint(&self) -> Option<u32> {
        let h = |v: u8| u8::try_from(u16::from(v).div_ceil(2)).unwrap_or(0x80);
        self.name_colour.map(|c| u32::from_be_bytes([h(c[3]), h(c[0]), h(c[1]), h(c[2])]))
    }
}

/// The parts of a player-style look a mod sets (render.look); the others stay the entity's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::client) struct Model {
    pub race: Option<u8>,
    pub face: Option<u16>,
    /// head, body, hands, legs, feet, main, sub, range (model ids).
    pub parts: [Option<u16>; 8],
}

/// The look's slot names in GrapIDTbl order after the face.
pub(super) const PARTS: [&str; 8] = ["head", "body", "hands", "legs", "feet", "main", "sub", "range"];

impl Model {
    pub fn applied(&self, l: crate::dat::character::Look) -> crate::dat::character::Look {
        let p = |k: usize, v: u16| self.parts[k].unwrap_or(v);
        crate::dat::character::Look {
            race: self.race.unwrap_or(l.race),
            face: self.face.unwrap_or(l.face),
            head: p(0, l.head),
            body: p(1, l.body),
            hands: p(2, l.hands),
            legs: p(3, l.legs),
            feet: p(4, l.feet),
            main: p(5, l.main),
            sub: p(6, l.sub),
            range: p(7, l.range),
        }
    }
}

fn info(lua: &Lua) -> std::rc::Rc<std::cell::RefCell<super::state::FrameInfo>> {
    lua.app_data_ref::<std::rc::Rc<std::cell::RefCell<super::state::FrameInfo>>>()
        .map(|f| f.clone())
        .unwrap_or_default()
}

pub(super) fn colour(v: Value) -> mlua::Result<Option<[u8; 4]>> {
    Ok(match v {
        Value::Table(t) => {
            let get = |k: &str, i: i64, d: u8| -> mlua::Result<u8> {
                Ok(t.get::<Option<u8>>(k)?.or(t.get::<Option<u8>>(i)?).unwrap_or(d))
            };
            Some([get("r", 1, 255)?, get("g", 2, 255)?, get("b", 3, 255)?, get("a", 4, 255)?])
        }
        _ => None,
    })
}

pub(super) fn install(lua: &Lua, g: &Table, mod_id: &str) -> mlua::Result<()> {
    let t = lua.create_table()?;
    let me = mod_id.to_string();
    t.set(
        "entity",
        lua.create_function(move |lua, (id, spec): (u32, Option<Table>)| {
            let spec = spec.map(|s| super::api::unhooked(lua, &s)).transpose()?;
            let info = info(lua);
            let mut f = info.borrow_mut();
            let Some(s) = spec else {
                if f.looks.get(&id).is_some_and(|l| l.0 == me) {
                    f.looks.remove(&id);
                }
                return Ok(());
            };
            let tint = match s.get::<Value>("tint")? {
                Value::Table(c) => {
                    let get = |k: &str, i: i64| -> mlua::Result<f32> {
                        Ok(c.get::<Option<f32>>(k)?.or(c.get::<Option<f32>>(i)?).unwrap_or(1.0))
                    };
                    Some([get("r", 1)?, get("g", 2)?, get("b", 3)?])
                }
                _ => None,
            };
            let look = Look {
                hidden: s.get::<Option<bool>>("hidden")?.unwrap_or(false),
                name: s.get::<Option<String>>("name")?,
                name_colour: colour(s.get("name_colour")?)?,
                alpha: s.get::<Option<f32>>("alpha")?.map(|a| a.clamp(0.0, 1.0)),
                tint,
                scale: s.get::<Option<f32>>("scale")?.map(|k| k.clamp(0.05, 20.0)),
            };
            f.looks.insert(id, (me.clone(), look));
            Ok(())
        })?,
    )?;
    let me = mod_id.to_string();
    t.set(
        "look",
        lua.create_function(move |lua, (id, spec): (u32, Option<Table>)| {
            let spec = spec.map(|s| super::api::unhooked(lua, &s)).transpose()?;
            let info = info(lua);
            let mut f = info.borrow_mut();
            let Some(s) = spec else {
                if f.models.get(&id).is_some_and(|m| m.0 == me) {
                    f.models.remove(&id);
                    f.models_ver += 1;
                }
                return Ok(());
            };
            let mut m =
                Model { race: s.get::<Option<u8>>("race")?, face: s.get::<Option<u16>>("face")?, ..Model::default() };
            if m.race.is_some_and(|r| !(1..=8).contains(&r)) {
                return Err(mlua::Error::runtime("render.look: race is 1..8"));
            }
            if m.face.is_some_and(|f| f > 0xff) {
                return Err(mlua::Error::runtime("render.look: face is 0..255"));
            }
            for (k, name) in PARTS.iter().enumerate() {
                let v = s.get::<Option<u16>>(*name)?;
                if v.is_some_and(|v| v > 0xfff) {
                    return Err(mlua::Error::runtime(format!("render.look: {name} is a model id 0..4095")));
                }
                m.parts[k] = v;
            }
            if f.models.get(&id) != Some(&(me.clone(), m)) {
                f.models.insert(id, (me.clone(), m));
                f.models_ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = mod_id.to_string();
    t.set(
        "clear",
        lua.create_function(move |lua, ()| {
            let info = info(lua);
            let mut f = info.borrow_mut();
            f.looks.retain(|_, l| l.0 != me);
            let n = f.models.len();
            f.models.retain(|_, m| m.0 != me);
            if f.models.len() != n {
                f.models_ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = mod_id.to_string();
    t.set(
        "shader",
        lua.create_function(move |lua, (id, src): (String, Option<String>)| {
            let info = info(lua);
            let mut f = info.borrow_mut();
            let at = f.shaders.iter().position(|s| s.0 == me && s.1 == id);
            match (src, at) {
                (Some(src), at) => {
                    f.shader_ver += 1;
                    let params = at.map_or([[0.0; 4]; 4], |k| f.shaders[k].4);
                    let pass = (me.clone(), id, f.shader_ver, std::sync::Arc::<str>::from(src), params);
                    match at {
                        Some(k) => f.shaders[k] = pass,
                        None => f.shaders.push(pass),
                    }
                }
                (None, Some(k)) => {
                    f.shaders.remove(k);
                }
                (None, None) => {}
            }
            Ok(())
        })?,
    )?;
    let me = mod_id.to_string();
    t.set(
        "shader_params",
        lua.create_function(move |lua, (id, params): (String, Vec<Table>)| {
            let params = params.iter().map(|p| super::api::unhooked(lua, p)).collect::<mlua::Result<Vec<_>>>()?;
            let info = info(lua);
            let mut f = info.borrow_mut();
            let Some(s) = f.shaders.iter_mut().find(|s| s.0 == me && s.1 == id) else {
                return Err(mlua::Error::runtime(format!("no shader {id}")));
            };
            // Each a {x, y, z, w} or a plain list; a value left out keeps what it was.
            for (k, v) in params.iter().take(4).enumerate() {
                for (j, name) in ["x", "y", "z", "w"].into_iter().enumerate() {
                    if let Some(x) = v.get::<Option<f32>>(name)?.or(v.get::<Option<f32>>(j as i64 + 1)?) {
                        s.4[k][j] = x;
                    }
                }
            }
            Ok(())
        })?,
    )?;
    // 1 (the game's distance) until a mod sets one, as render.camera() gives it.
    t.set("camera_distance", lua.create_function(|lua, ()| Ok(super::super::camera::scale(&world(lua)?.camst)))?)?;
    t.set(
        "set_camera_distance",
        lua.create_function(|lua, k: f32| {
            super::api::push_op(lua, super::Op::CameraDistance(k))?;
            Ok(())
        })?,
    )?;
    t.set(
        "camera",
        lua.create_function(|lua, ()| {
            let w = world(lua)?;
            let st = &w.camst;
            let out = lua.create_table()?;
            out.set("distance", if st.dist > 0.0 { st.dist } else { 1.0 })?;
            out.set("max_distance", super::super::camera::max_dist(st))?;
            out.set("speed", super::super::camera::speed(st))?;
            out.set("battle_distance", st.battle)?;
            out.set("first_person", st.first)?;
            let e = &st.extras;
            out.set("zoom", if e.true_zoom { "distance" } else { "game" })?;
            out.set("lock", e.lock)?;
            out.set("offset_x", e.offset.0 * 100.0)?;
            out.set("offset_y", e.offset.1 * 100.0)?;
            out.set("view_reset", e.view_reset)?;
            let c = super::super::camera::view(w);
            for (k, v) in [("eye", c.eye), ("look", c.target)] {
                let p = lua.create_table()?;
                p.set("x", v.x)?;
                p.set("y", v.y)?;
                p.set("z", v.z)?;
                out.set(k, p)?;
            }
            Ok(out)
        })?,
    )?;
    t.set(
        "set_camera",
        lua.create_function(|lua, o: Table| {
            let battle = match o.get::<Value>("battle_distance")? {
                Value::Boolean(false) => Some(None),
                Value::Nil => None,
                v => Some(Some(lua.unpack::<f32>(v)?)),
            };
            // Every field read first, so a bad one changes nothing.
            let (speed, max, dist) = (
                o.get::<Option<f32>>("speed")?,
                o.get::<Option<f32>>("max_distance")?,
                o.get::<Option<f32>>("distance")?,
            );
            let zoom = match o.get::<Option<String>>("zoom")?.as_deref() {
                None => None,
                Some("distance") => Some(true),
                Some("game") => Some(false),
                Some(z) => {
                    return Err(mlua::Error::runtime(format!("zoom must be \"distance\" or \"game\", not {z:?}")));
                }
            };
            let pct = |k: &str| -> mlua::Result<Option<f32>> { Ok(o.get::<Option<f32>>(k)?.map(|v| v / 100.0)) };
            let (lock, reset) = (o.get::<Option<bool>>("lock")?, o.get::<Option<bool>>("view_reset")?);
            let (x, y) = (pct("offset_x")?, pct("offset_y")?);
            // The new limits first, so a distance given with them is clamped to them.
            super::api::push_op(lua, super::Op::Camera(speed, max, battle))?;
            if let Some(d) = dist {
                super::api::push_op(lua, super::Op::CameraDistance(d))?;
            }
            if zoom.is_some() || lock.is_some() || x.is_some() || y.is_some() || reset.is_some() {
                super::api::push_op(lua, super::Op::CameraExtras { zoom, lock, x, y, reset })?;
            }
            Ok(())
        })?,
    )?;
    photo_api(lua, &t)?;
    g.set("render", t)?;
    Ok(())
}

/// A pose as Lua sees it: x, y, z, yaw / pitch / roll in degrees, focal, focus.
fn pose_table(lua: &Lua, p: &photo::Pose) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    out.set("x", p.eye.x)?;
    out.set("y", p.eye.y)?;
    out.set("z", p.eye.z)?;
    out.set("yaw", p.yaw.to_degrees())?;
    out.set("pitch", p.pitch.to_degrees())?;
    out.set("roll", p.roll.to_degrees())?;
    out.set("focal", p.focal)?;
    out.set("focus", p.focus)?;
    Ok(out)
}

fn degrees(t: &Table, k: &str) -> mlua::Result<Option<f32>> {
    Ok(t.get::<Option<f32>>(k)?.map(f32::to_radians))
}

/// The pose fields a table gives (the eye only with all of x, y and z).
fn pose_fields(t: &Table) -> mlua::Result<photo::Req> {
    let eye = match (t.get::<Option<f32>>("x")?, t.get::<Option<f32>>("y")?, t.get::<Option<f32>>("z")?) {
        (Some(x), Some(y), Some(z)) => Some(glam::Vec3::new(x, y, z)),
        _ => None,
    };
    Ok(photo::Req::Set {
        eye,
        yaw: degrees(t, "yaw")?,
        pitch: degrees(t, "pitch")?,
        roll: degrees(t, "roll")?,
        focal: t.get("focal")?,
        focus: t.get("focus")?,
        speed: t.get("speed")?,
    })
}

/// A local look field: a value, false (given back), or absent.
fn maybe<T: mlua::FromLua>(lua: &Lua, t: &Table, k: &str) -> mlua::Result<Option<Option<T>>> {
    match t.get::<Value>(k)? {
        Value::Nil => Ok(None),
        Value::Boolean(false) => Ok(Some(None)),
        v => Ok(Some(Some(lua.unpack::<T>(v)?))),
    }
}

/// The local looks and the animation hold a set_photo table gives, as requests (none when it gives none).
fn look_fields(lua: &Lua, t: &Table) -> mlua::Result<Vec<photo::Req>> {
    let weather = match maybe::<i64>(lua, t, "weather")? {
        Some(Some(n)) if !(0..photo::WEATHERS as i64).contains(&n) => {
            return Err(mlua::Error::runtime("weather is a zone weather number, 0..19"));
        }
        v => v.map(|v| v.map(|n| n as u16)),
    };
    let minute =
        maybe::<f32>(lua, t, "hour")?.map(|v| v.filter(|h| h.is_finite()).map(|h| (h.rem_euclid(24.0) * 60.0) as u32));
    let dof = maybe::<f32>(lua, t, "dof")?.map(|v| v.filter(|d| d.is_finite()).map(|d| d.clamp(0.0, 100.0) as u32));
    let (paused, at) = (t.get::<Option<bool>>("pause")?, t.get::<Option<f32>>("frame")?);
    let mut r = Vec::new();
    if weather.is_some() || minute.is_some() || dof.is_some() {
        r.push(photo::Req::Look { weather, minute, dof });
    }
    if paused.is_some() || at.is_some() {
        r.push(photo::Req::Anim { paused, at });
    }
    Ok(r)
}

/// render.photo / set_photo / photo_shots / set_photo_shots / photo_play: photo mode (client/photo.rs).
fn photo_api(lua: &Lua, t: &Table) -> mlua::Result<()> {
    t.set(
        "photo",
        lua.create_function(|lua, ()| {
            let w = world(lua)?;
            let Some(p) = w.photo.as_ref() else { return Ok(Value::Nil) };
            let out = pose_table(lua, &p.pose)?;
            out.set("speed", p.speed)?;
            out.set("shots", p.shots.len())?;
            out.set("playing", p.play.is_some())?;
            out.set("looped", p.play.is_some_and(|q| q.looped))?;
            out.set("at", p.play.map_or(0.0, |q| q.at))?;
            out.set("length", photo::length(&p.shots, p.play.is_some_and(|q| q.looped)))?;
            out.set("mine", p.owner == super::api::mod_id(lua)?)?;
            // As asked: the drawn ones ease toward these.
            out.set("weather", p.weather_want)?;
            out.set("hour", p.minute_want.map(|m| m as f32 / 60.0))?;
            out.set("dof", p.dof)?;
            out.set("paused", p.anim.paused)?;
            out.set("frame", p.anim.at / 60.0)?;
            Ok(Value::Table(out))
        })?,
    )?;
    t.set(
        "set_photo",
        lua.create_function(|lua, v: Value| {
            let me = super::api::mod_id(lua)?;
            let reqs = match v {
                Value::Boolean(false) | Value::Nil => vec![photo::Req::Stop],
                Value::Boolean(true) => vec![photo::Req::Start],
                Value::Table(t) => {
                    let mut r = Vec::new();
                    match t.get::<Option<bool>>("on")? {
                        Some(false) => return push(lua, me, vec![photo::Req::Stop]),
                        Some(true) => r.push(photo::Req::Start),
                        None => {}
                    }
                    r.push(pose_fields(&t)?);
                    r.extend(look_fields(lua, &t)?);
                    r
                }
                _ => return Err(mlua::Error::runtime("set_photo takes true, false or a pose table")),
            };
            push(lua, me, reqs)
        })?,
    )?;
    t.set(
        "photo_shots",
        lua.create_function(|lua, ()| {
            let out = lua.create_table()?;
            if let Some(p) = world(lua)?.photo.as_ref() {
                for (i, s) in p.shots.iter().enumerate() {
                    let r = pose_table(lua, &s.pose)?;
                    r.set("secs", s.secs)?;
                    out.set(i + 1, r)?;
                }
            }
            Ok(out)
        })?,
    )?;
    t.set(
        "set_photo_shots",
        lua.create_function(|lua, list: Table| {
            let mut shots = Vec::new();
            for r in list.sequence_values::<Table>() {
                let r = r?;
                let (Some(x), Some(y), Some(z)) = (r.get("x")?, r.get("y")?, r.get("z")?) else {
                    return Err(mlua::Error::runtime("a shot needs x, y and z"));
                };
                shots.push(photo::Shot {
                    pose: photo::Pose {
                        eye: glam::Vec3::new(x, y, z),
                        yaw: degrees(&r, "yaw")?.unwrap_or(0.0),
                        pitch: degrees(&r, "pitch")?.unwrap_or(0.0),
                        roll: degrees(&r, "roll")?.unwrap_or(0.0),
                        focal: r.get::<Option<f32>>("focal")?.unwrap_or(350.0),
                        focus: r.get::<Option<f32>>("focus")?.unwrap_or(5.0),
                    },
                    secs: r.get::<Option<f32>>("secs")?.unwrap_or(photo::SECS_DEFAULT),
                });
            }
            let me = super::api::mod_id(lua)?;
            push(lua, me, vec![photo::Req::Shots(shots)])
        })?,
    )?;
    t.set(
        "photo_play",
        lua.create_function(|lua, v: Value| {
            let req = match v {
                Value::Boolean(false) => photo::Req::Play(None),
                Value::Nil | Value::Boolean(true) => photo::Req::Play(Some((0, false))),
                Value::Table(t) => {
                    let from = (t.get::<Option<i64>>("from")?.unwrap_or(1).max(1) - 1) as usize;
                    photo::Req::Play(Some((from, t.get::<Option<bool>>("loop")?.unwrap_or(false))))
                }
                _ => return Err(mlua::Error::runtime("photo_play takes true, false or {from, loop}")),
            };
            let me = super::api::mod_id(lua)?;
            push(lua, me, vec![req])
        })?,
    )?;
    Ok(())
}

fn push(lua: &Lua, me: String, reqs: Vec<photo::Req>) -> mlua::Result<()> {
    for r in reqs {
        super::api::push_op(lua, super::Op::Photo(me.clone(), r))?;
    }
    Ok(())
}
