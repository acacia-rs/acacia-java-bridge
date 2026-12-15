//! The two packets that carry block entity NBT, with the tag written as a nameless compound root (not acacia's
//! `OptionalNbtCompound` path, which writes the type byte twice: docs/PROTOCOL_AUDIT.md).

use acacia_java_proto::{
    Error, VarInt, Wire,
    actions::BlockPos,
    ids::play::clientbound as id,
    server::play::chunks::{chunk_packet::BlockEntity, heightmap::Heightmap, light::LightData},
    tag::Tag,
};
use azalea_registry::Registry;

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
    BlockEntity::new(x, y, z, be.kind.to_u32() as i32, None).write(&mut out);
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
    VarInt(be.kind.to_u32() as i32).write(&mut out);
    out.extend(network_nbt(&be.tag));
    Outgoing::acacia(id::BLOCK_ENTITY_DATA, &Body(&out))
}

#[cfg(test)]
mod tests {
    use azalea_core::position::BlockPos as AzaleaPos;
    use azalea_protocol::{
        packets::{
            ProtocolPacket,
            game::{ClientboundGamePacket, c_block_entity_data::ClientboundBlockEntityData},
        },
        simdnbt::owned::{BaseNbt, Nbt, NbtCompound, NbtList},
    };
    use azalea_registry::builtin::BlockEntityKind;

    use super::*;

    /// A chunk list entry ends in the same single-root NBT: type byte 10 once, then the entries.
    #[test]
    fn chunk_entry_has_one_root_byte() {
        let tag = Tag::Compound(vec![("a".into(), Tag::Byte(1))]);
        let be = JavaBlockEntity { pos: [1, 2, 3], kind: BlockEntityKind::Sign, tag };
        let entry = chunk_entry(&be);
        assert_eq!(entry[entry.len() - 7..], [10, 1, 0, 1, 97, 1, 0]);
    }

    /// What master sent: azalea's `ClientboundBlockEntityData` (id and body), simdnbt writing the tag.
    #[test]
    fn block_entity_data_is_what_azalea_wrote() {
        for (kind, pos) in [(BlockEntityKind::Sign, [-45, 70, 115]), (BlockEntityKind::Banner, [3, -60, -9])] {
            let mut simd = NbtCompound::new();
            simd.insert("messages", NbtList::from(vec!["é😀\0x".to_owned()]));
            simd.insert("is_waxed", 1i8);
            let tag = Tag::Compound(vec![
                ("messages".into(), Tag::List(vec![Tag::String("é😀\0x".into())])),
                ("is_waxed".into(), Tag::Byte(1)),
            ]);
            let be = JavaBlockEntity { pos, kind, tag };
            let packet = ClientboundGamePacket::BlockEntityData(ClientboundBlockEntityData {
                pos: AzaleaPos::new(pos[0], pos[1], pos[2]),
                block_entity_type: kind,
                tag: Nbt::Some(BaseNbt::new("", simd)),
            });
            let mut want = vec![packet.id() as u8];
            packet.write(&mut want).unwrap();
            let Outgoing::Frame(got) = block_entity_data(&be);
            assert_eq!(got, want, "{kind:?}");
        }
    }
}
