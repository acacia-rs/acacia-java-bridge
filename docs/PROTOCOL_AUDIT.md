# Protocol audit: azalea 8041a14 against vanilla 26.3

azalea's `26.3` branch can lag the real protocol, and the headless probe cannot see it: it decodes with azalea, which
reads back what azalea wrote. Every packet the bridge sends or reads through azalea was compared with the vanilla
26.3 codec (`~/.jdks/temurin-25/bin/javap -p -c` on `minecraft-merged.jar`, down to the nested codec classes).

Method and sources:

- Packet ids: azalea's `ClientboundGamePacket`/`ServerboundGamePacket` order against `reports/packets.json` of the
  26.3 server (all 69 serverbound, all 144 clientbound ids agree; four `debug/*` clientbound names differ, none sent).
- Registry ids: every builtin registry azalea enumerates by position (entity type, item, block entity type, menu,
  sound event, particle, data component, villager type/profession, mob effect, attribute, ...) against
  `reports/registries.json`: all 29 compared registries are identical, so a registry-typed field is a VarInt of the
  right number. Data-driven registries (dimension type, enchantment, variants, world clock) come from `data/config.bin`.
- Entity data serializer ids (0..43) against `EntityDataSerializers`'s registration order: identical.
- azalea reads and writes plain `#[derive(AzBuf)]` enums as a VarInt; ints are big-endian unless `#[var]`.

## Mismatches found

| Packet | Verdict | Evidence | Fix |
|---|---|---|---|
| ForgetLevelChunk | wrong bytes for negative x | vanilla `ChunkPos.pack` = `x & 0xFFFFFFFF \| z << 32`; azalea's `u64::from(ChunkPos)` is `(x as u64) \| (z as u64) << 32`, which sign-extends x and overwrites z with ones | `packets::forget_level_chunk_frame`, via `Outgoing::from`; unit test; probe flags a forget of a never-sent chunk |
| LevelParticles options | wrong or missing for 9 kinds | vanilla options: `dragon_breath` float; `effect`, `instant_effect` int ARGB + float; `flash`, `tinted_leaves`, `entity_effect` int ARGB; `dust_pillar`, `block_crumble` block state VarInt; `trail` Vec3 + int + VarInt; `item` is `ItemStackTemplate` (item, count, patch; a stack is count, item, patch). azalea's variants for the first eight are unit, so the client reads the next packet bytes as options; its item default writes an empty stack | `particles::ParticleOptions` (also makes the unset defaults visible: opaque ARGB, dust scale 1, red dust); unit tests. The bridge's tables send all nine (`breaking_item_icon`, `dragon_breath_lingering`, `evoker_spell`, `mobspell_emitter`, `splash_spell_emitter`, `smash_ground_particle`, `biome_tinted_leaves_particle`, `creakingcrumble`, `geyseropt:flash`) |
| PlayerAction (serverbound) | action enum off by one from wire value 1 | vanilla: START_DESTROY_BLOCK 0, CHANGE_DESTROY_DIRECTION 1, ABORT 2, STOP 3, DROP_ALL 4, DROP 5, RELEASE 6, SWAP 7, STAB 8; azalea has no CHANGE_DESTROY_DIRECTION or STAB. A real abort decoded as `StopDestroyBlock`, so the bridge never saw it; `CHANGE_DESTROY_DIRECTION` decoded as an abort | `serverbound::keep` rewrites the action before azalea decodes it and drops the two azalea cannot represent (reader task in `java/io.rs`); unit test decodes all nine |
| Login, Respawn | previous game mode VarInt, not i8 | found 2026-11-03 | `packets::Login`, `Respawn` |
| LevelParticles layout | particle first, three max speeds, VarInt count, randomization | found 2026-11-04 | `particles::level_particles_frame` |

Latent, not reachable from the bridge today:

- `PlayerInfoUpdate` write skips the `update_list_order` and `update_hat` actions (read handles them). The bridge sets
  only `add_player` and `update_listed`. Writing either action would shift every later entry.
- `RelativeMovements` write emits the bitset least-significant byte first; vanilla's `Relative.SET_STREAM_CODEC` is a
  big-endian int. The bridge only sends all-absolute (zero), which is the same either way.
- `SoundSource` lacks vanilla's `UI` (10); `Animate` has a `Hurt` (1) vanilla no longer has. Neither is sent.

## Clientbound packets the bridge sends (play)

OK means field order, widths and VarInt/fixed choices agree with the vanilla codec.

| Packet | Verdict | Evidence |
|---|---|---|
| AddEntity | OK | VarInt id, UUID, entity type (registry VarInt), 3 doubles, LpVec3 movement, 3 bytes, VarInt data. LpVec3 write is byte, byte, int, VarInt (javap `LpVec3.write`), same as azalea |
| Animate | OK | VarInt id, byte action (azalea's one-byte VarInt for 0..5) |
| BlockChangedAck | OK | VarInt |
| BlockEntityData | OK | BlockPos long, block entity type registry VarInt, nameless compound |
| BlockUpdate | OK | BlockPos long, block state id VarInt |
| ChunkBatchFinished / ChunkBatchStart | OK | VarInt / empty |
| ContainerClose | OK | container id VarInt |
| ContainerSetContent | OK | container id VarInt, state id VarInt, list of optional stacks, carried stack |
| ContainerSetData | OK | container id VarInt, 2 shorts |
| ContainerSetSlot | OK | container id VarInt, state id VarInt, short slot, optional stack |
| CustomPayload | OK | identifier then raw bytes (type-dispatched in vanilla; real client run) |
| Disconnect | OK | component as nameless NBT (`TRUSTED_CONTEXT_FREE_STREAM_CODEC`); azalea writes a compound, which the codec accepts |
| EntityEvent | OK | int entity id, byte event |
| EntityPositionSync | OK | VarInt id, PositionPath (VarInt type + 3 doubles, stepped list not sent), float yRot, float xRot, bool; azalea `LookDirection` is y_rot then x_rot |
| ForgetLevelChunk | fixed | see above |
| GameEvent | OK | byte, float; ids 0..13 listed in vanilla `Type` match azalea |
| HurtAnimation | OK | VarInt id, float |
| KeepAlive | OK | long |
| LevelChunkWithLight | OK | int x, int z; heightmaps map (VarInt size, `Heightmap.Types` VarInt, long array); section bytes; block entity list (packed xz byte, short y, type VarInt, optional compound); light data: four BitSets (VarInt byte count, little-endian bytes), two lists of 2048-byte arrays. Heightmap type order matches |
| LevelEvent | OK | int, BlockPos, int, bool |
| LevelParticles | fixed | see above |
| LightUpdate | OK | VarInt x, VarInt z, light data as above |
| OpenScreen | OK | container id VarInt, menu registry VarInt, component |
| PlayerInfoRemove | OK | list of UUID |
| PlayerInfoUpdate | OK for the actions used | action set byte; per entry UUID, then name (16) and properties (VarInt count; name, value, optional signature) for add_player; listed bool. See latent note |
| PlayerPosition | OK | VarInt id, pos, delta, yRot, xRot, relative flags int |
| RemoveEntities | OK | VarInt list |
| RotateHead | OK | VarInt, byte |
| SectionBlocksUpdate | OK | `SectionPos` long (azalea packs it the same way), VarInt count, VarLong `state << 12 \| x << 8 \| z << 4 \| y`; no light flag in 26.3 |
| SetChunkCacheCenter | OK | 2 VarInts |
| SetCursorItem | OK | optional stack |
| SetEntityData | OK | index byte, serializer VarInt, value, 0xFF end. Serializer ids all agree. Values used: byte, int (VarInt), float, bool, optional component, pose (VarInt; 18 poses in the same order), item stack, cat and wolf variants (registry VarInt), villager data (type, profession registry VarInt; level VarInt) |
| SetEntityMotion | OK | VarInt, LpVec3 |
| SetEquipment | OK | VarInt id, per slot byte (ordinal; bit 7 = more follow) + optional stack. Slot order MAINHAND 0 .. SADDLE 7 matches |
| SetExperience | OK | float, VarInt, VarInt |
| SetHealth | OK | float, VarInt food, float |
| SetHeldSlot | OK | VarInt |
| SetTime | OK | long game time; map (VarInt size; world clock registry VarInt; `ClockNetworkState` VarLong ticks, float partial, float rate) |
| Sound | OK | holder (VarInt id + 1, 0 = inline), source VarInt (0..9 match), 3 ints, 2 floats, long seed |
| SoundEntity | OK | holder, source, VarInt entity id, 2 floats, long |
| SystemChat | OK | component, bool |
| UpdateRecipes | OK | map of property set key to item list; stonecutter list of (ingredient, slot display) |
| Item stacks (everywhere) | OK | count VarInt, item registry VarInt, patch (VarInt added, VarInt removed, entries). Components the bridge sets: custom name, damage, max damage, dyed colour (int), glint override (bool), enchantments and stored enchantments (map of holder VarInt to VarInt level), lore (list of components); component ids agree with the registry |

Login and configuration (all exercised by every real-client join):

| Packet | Verdict | Evidence |
|---|---|---|
| LoginDisconnect | OK | JSON string (`ByteBufCodecs.lenientJson`) |
| LoginFinished | OK | game profile, session UUID |
| LoginCompression | OK | VarInt |
| SelectKnownPacks, FinishConfiguration | OK | list of known packs / empty |
| config.bin replay | n/a | raw frames recorded from a vanilla 26.3 server |

## Serverbound packets the bridge reads

| Packet | Verdict | Evidence |
|---|---|---|
| AcceptTeleportation | OK | VarInt, Vec3, two floats |
| Attack | OK | VarInt entity id; exists in 26.3 |
| Chat | OK | string(256), instant long, salt long, optional signature, last-seen update. The bridge reads only the message |
| ChatCommand / ChatCommandSigned | OK | command string / plus timestamp, salt, signatures, last-seen. The bridge reads only the command |
| ClientCommand | OK | VarInt enum, PerformRespawn 0 |
| ContainerButtonClick | OK | 2 VarInts |
| ContainerClick | OK | container id, state id, short slot, byte button, VarInt input type (Pickup .. PickupAll same order), changed-slot map, hashed carried stack (item, count, added hashes, removed ids) |
| ContainerClose | OK | VarInt |
| CustomPayload | not verified | type-dispatched in vanilla; identifier plus raw bytes is the normal encoding |
| Interact | OK | VarInt id, hand VarInt, LpVec3, bool |
| MovePlayerPos / PosRot / Rot | OK | doubles, floats, flags byte (on ground bit 0, horizontal collision bit 1) |
| PlayerAbilities | OK | byte, flying = 2 |
| PlayerAction | fixed | see above |
| PlayerCommand | OK | VarInt id, VarInt enum (same order), VarInt data |
| PlayerInput | OK | byte, forward 1 .. sprint 64 |
| Punch | OK | empty; exists in 26.3 (id 46) |
| RenameItem | OK | string |
| SetCarriedItem | OK | short |
| UseItemOn | OK | hand VarInt, block hit (BlockPos, direction VarInt, 3 floats, inside bool, world border bool), VarInt sequence |

## Not verifiable here

- The chunk section buffer (`chunks/encode.rs`) is hand-built, not azalea; the real client renders it, and a wrong
  palette or bit width shows up as garbage terrain or a disconnect.
- `ChatCommandSigned`'s argument signature entries, `MessageSignature` width and the last-seen bitset width were
  matched by shape only; the bridge never reads those fields.
- `CustomPayload` bodies in both directions are opaque to the audit.
- Registry numbers come from `reports/registries.json` for the 26.3 server; if the jar and the report ever disagree,
  `tools/qa-sounds.py` does the same comparison against the client's own registration order for sounds.
- `tools/qa-shots.sh protocol` (real client, 2026-11-05) passed: seven particle commands, a teleport west and back,
  client log clean, still in the world. The shots show no visible particles, so colour and scale are unchecked;
  the check proves no disconnect, not appearance. The negative-x forget is covered by the unit test only.
