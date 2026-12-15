//! The two packets that carry block entity NBT, with the tag written as a nameless compound root (not acacia's
//! `OptionalNbtCompound` path, which writes the type byte twice: docs/PROTOCOL_AUDIT.md).

use acacia_java_proto::{
    Error, VarInt, Wire,
    actions::BlockPos,
    ids::play::clientbound as id,
    server::play::chunks::{chunk_packet::BlockEntity, heightmap::Heightmap, light::LightData},
    tag::Tag,
};

use super::blockentity::JavaBlockEntity;
use crate::java::io::Outgoing;

/// An already encoded packet body.
struct Body<'a>(&'a [u8]);

impl Wire for Body<'_> {
    fn read(_: &mut &[u8]) -> Result<Self, Error> {
        Err(Error::Invalid("write-only body"))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self.0);
    }
}

fn network_nbt(tag: &Tag) -> Vec<u8> {
    let mut out = Vec::new();
    tag.write_root(&mut out);
    out
}

/// A chunk list entry: acacia's, with its no-tag byte replaced by the NBT.
fn chunk_entry(be: &JavaBlockEntity) -> Vec<u8> {
    let [x, y, z] = be.pos;
    let mut out = Vec::new();
    BlockEntity::new(x, y, z, be.kind.0, None).write(&mut out);
    out.pop();
    out.extend(network_nbt(&be.tag));
    out
}

/// The body of `level_chunk_with_light`.
pub fn level_chunk(x: i32, z: i32, heightmaps: &[Heightmap], buffer: &[u8], entities: &[JavaBlockEntity], light: &LightData) -> Vec<u8> {
    let mut out = Vec::new();
    x.write(&mut out);
    z.write(&mut out);
    VarInt(heightmaps.len() as i32).write(&mut out);
    heightmaps.iter().for_each(|h| h.write(&mut out));
    VarInt(buffer.len() as i32).write(&mut out);
    out.extend_from_slice(buffer);
    VarInt(entities.len() as i32).write(&mut out);
    entities.iter().for_each(|be| out.extend(chunk_entry(be)));
    light.write(&mut out);
    out
}

pub fn chunk_frame(body: &[u8]) -> Outgoing {
    Outgoing::acacia(id::LEVEL_CHUNK_WITH_LIGHT, &Body(body))
}

pub fn block_entity_data(be: &JavaBlockEntity) -> Outgoing {
    let mut out = Vec::new();
    BlockPos(be.pos).write(&mut out);
    VarInt(be.kind.0).write(&mut out);
    out.extend(network_nbt(&be.tag));
    Outgoing::acacia(id::BLOCK_ENTITY_DATA, &Body(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::BlockEntityKind;

    /// A chunk list entry ends in the same single-root NBT: type byte 10 once, then the entries.
    #[test]
    fn chunk_entry_has_one_root_byte() {
        let tag = Tag::Compound(vec![("a".into(), Tag::Byte(1))]);
        let be = JavaBlockEntity { pos: [1, 2, 3], kind: BlockEntityKind::named("sign"), tag };
        let entry = chunk_entry(&be);
        assert_eq!(entry[entry.len() - 7..], [10, 1, 0, 1, 97, 1, 0]);
    }

    /// Vanilla's frame: id, `BlockPos` long, type VarInt, then the nameless compound with modified UTF-8 strings
    /// (NUL as C0 80, the emoji as two surrogates).
    #[test]
    fn block_entity_data_is_the_vanilla_frame() {
        let (kind, pos) = (BlockEntityKind::named("sign"), [-45, 70, 115]);
        let tag = Tag::Compound(vec![
            ("messages".into(), Tag::List(vec![Tag::String("é😀\0x".into())])),
            ("is_waxed".into(), Tag::Byte(1)),
        ]);
        let mut want = vec![id::BLOCK_ENTITY_DATA as u8];
        BlockPos(pos).write(&mut want);
        VarInt(kind.0).write(&mut want);
        want.extend([10, 9, 0, 8, b'm', b'e', b's', b's', b'a', b'g', b'e', b's', 8, 0, 0, 0, 1, 0, 11]);
        want.extend([0xC3, 0xA9, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80, 0xC0, 0x80, b'x']);
        want.extend([1, 0, 8, b'i', b's', b'_', b'w', b'a', b'x', b'e', b'd', 1, 0]);
        let Outgoing::Frame(got) = block_entity_data(&JavaBlockEntity { pos, kind, tag });
        assert_eq!(got, want);
    }
}
