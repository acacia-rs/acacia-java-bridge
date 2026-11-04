//! `LevelEventGeneric`: the event id and its data come as named NBT tags. The position is searched for by name
//! (`x`/`y`/`z`, `posX`, `origin_x`, a `pos` list), the particle comes from the `lgeneric` rows of the hand table.

use acacia_bot::proto::{
    nbt::{Nbt, Value},
    packets::{LevelEventEvent, LevelEventGeneric},
    types::Vec3f,
};
use azalea_entity::particle::Particle;
use azalea_protocol::packets::game::ClientboundGamePacket;

use super::{
    particles::{Burst, particle},
    sounds::Miss,
    table::TABLES,
};

const GENERIC_BURST: Burst = Burst { count: 6, spread: 0.3 };

pub fn translate(p: &LevelEventGeneric) -> Result<ClientboundGamePacket, Miss> {
    let id = decode_id(p.event_id);
    let name = format!("{:?}", LevelEventEvent::from_raw(id));
    let kind = *TABLES.lgeneric.get(name.as_str()).ok_or_else(|| format!("generic {name} ({id})"))?;
    let at = position(&p.nbt).ok_or_else(|| format!("generic {name} without a position"))?;
    Ok(particle(Particle::from(kind), &at, GENERIC_BURST))
}

/// acacia reads the id as a plain varint, but the wire carries it zigzag-encoded (9801 shows as 19602).
pub fn decode_id(raw: u32) -> i64 {
    i64::from((raw >> 1) as i32 ^ -((raw & 1) as i32))
}

fn number(value: &Value) -> Option<f64> {
    Some(match value {
        Value::Byte(v) => f64::from(*v),
        Value::Short(v) => f64::from(*v),
        Value::Int(v) => f64::from(*v),
        Value::Long(v) => *v as f64,
        Value::Float(v) => f64::from(*v),
        Value::Double(v) => *v,
        _ => return None,
    })
}

/// Every numeric tag, nested compounds flattened, by lowercase name; a list of three numbers is `name` x, y, z.
fn numbers(name: &str, value: &Value, out: &mut Vec<(String, f64)>) {
    let name = name.to_lowercase();
    match value {
        Value::Compound(entries) => entries.iter().for_each(|(k, v)| numbers(k, v, out)),
        Value::List(list) if list.items.len() == 3 => {
            for (axis, item) in ["x", "y", "z"].iter().zip(&list.items) {
                if let Some(v) = number(item) {
                    out.push((format!("{name}{axis}"), v));
                }
            }
        }
        v => out.extend(number(v).map(|n| (name, n))),
    }
}

/// The first prefix that has all three of `<prefix>x`, `<prefix>y` and `<prefix>z` (the prefix may be empty or
/// end in `_`).
pub fn position(tags: &[Nbt]) -> Option<Vec3f> {
    let mut all = Vec::new();
    tags.iter().for_each(|t| numbers(&t.name, &t.value, &mut all));
    let find = |key: &str| all.iter().find(|(k, _)| k == key).map(|(_, v)| *v as f32);
    all.iter().find_map(|(k, _)| {
        let prefix = k.strip_suffix('x')?;
        Some(Vec3f { x: find(k)?, y: find(&format!("{prefix}y"))?, z: find(&format!("{prefix}z"))? })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str, value: Value) -> Nbt {
        Nbt { name: name.into(), value }
    }

    #[test]
    fn zigzag() {
        assert_eq!(decode_id(19602), 9801);
        assert_eq!(decode_id(2), 1);
        assert_eq!(decode_id(3), -2);
    }

    #[test]
    fn positions() {
        let flat = [tag("posX", Value::Float(1.5)), tag("posY", Value::Float(-60.0)), tag("posZ", Value::Float(2.0))];
        assert_eq!(position(&flat), Some(Vec3f { x: 1.5, y: -60.0, z: 2.0 }));
        let nested = [tag("origin", Value::Compound(vec![("x".into(), Value::Int(3)), ("y".into(), Value::Int(4)), ("z".into(), Value::Int(5))]))];
        assert_eq!(position(&nested), Some(Vec3f { x: 3.0, y: 4.0, z: 5.0 }));
        let list = [tag("pos", Value::List(acacia_bot::proto::nbt::List { tag: 5, items: vec![Value::Float(1.0), Value::Float(2.0), Value::Float(3.0)] }))];
        assert_eq!(position(&list), Some(Vec3f { x: 1.0, y: 2.0, z: 3.0 }));
        assert_eq!(position(&[tag("ableToSleep", Value::Int(1))]), None);
    }
}
