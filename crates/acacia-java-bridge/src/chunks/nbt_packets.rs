//! The two packets that carry block entity NBT, with the tags written by simdnbt. acacia's `Tag` writes strings as
//! plain UTF-8 where vanilla's `writeUTF` is modified UTF-8 (docs/PROTOCOL_AUDIT.md, "acacia gaps"), and a sign's emoji
//! would disconnect the client. Everything else in them is acacia's.

use acacia_java_proto::{
    Error, VarInt, Wire,
    actions::BlockPos,
    ids::play::clientbound as id,
    server::play::chunks::{chunk_packet::BlockEntity, heightmap::Heightmap, light::LightData},
};
use azalea_buf::AzBuf;
use azalea_protocol::{common::optional_compound_tag::OptionalNbtCompound, simdnbt::owned::NbtCompound};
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

/// A nameless compound root, as `OptionalNbtCompound` writes it.
fn network_nbt(tag: &NbtCompound) -> Vec<u8> {
    let mut out = Vec::new();
    OptionalNbtCompound(Some(tag.clone())).azalea_write(&mut out).expect("a Vec takes any write");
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
