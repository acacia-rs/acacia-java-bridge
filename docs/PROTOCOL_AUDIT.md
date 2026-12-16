# Protocol audit: azalea 8041a14 against vanilla 26.3

azalea's `26.3` branch can lag the real protocol. The headless probe used to decode with azalea and so could not see it;
it now decodes with acacia-java-proto, which reads back what the bridge wrote (same blind spot, so Login, Respawn,
LevelParticles, MapItemData and the command tree stay hand-read in the probe). Every packet the bridge sends or reads through azalea was compared with the vanilla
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
| ForgetLevelChunk | wrong bytes for negative x | vanilla `ChunkPos.pack` = `x & 0xFFFFFFFF \| z << 32`; azalea's `u64::from(ChunkPos)` is `(x as u64) \| (z as u64) << 32`, which sign-extends x and overwrites z with ones | acacia-java-proto's `ForgetLevelChunk` (`java/ported.rs`); `ported_tests_hand`; probe flags a forget of a never-sent chunk |
| LevelParticles options | wrong or missing for 9 kinds | vanilla options: `dragon_breath` float; `effect`, `instant_effect` int ARGB + float; `flash`, `tinted_leaves`, `entity_effect` int ARGB; `dust_pillar`, `block_crumble` block state VarInt; `trail` Vec3 + int + VarInt; `item` is `ItemStackTemplate` (item, count, patch; a stack is count, item, patch). azalea's variants for the first eight are unit, so the client reads the next packet bytes as options; its item default writes an empty stack | `effects/java_particle.rs` onto acacia's `Options` (also makes the unset defaults visible: opaque ARGB, dust scale 1, red dust); unit tests. The bridge's tables send all nine (`breaking_item_icon`, `dragon_breath_lingering`, `evoker_spell`, `mobspell_emitter`, `splash_spell_emitter`, `smash_ground_particle`, `biome_tinted_leaves_particle`, `creakingcrumble`, `geyseropt:flash`) |
| PlayerAction (serverbound) | action enum off by one from wire value 1 | vanilla: START_DESTROY_BLOCK 0, CHANGE_DESTROY_DIRECTION 1, ABORT 2, STOP 3, DROP_ALL 4, DROP 5, RELEASE 6, SWAP 7, STAB 8; azalea has no CHANGE_DESTROY_DIRECTION or STAB. A real abort decoded as `StopDestroyBlock`, so the bridge never saw it; `CHANGE_DESTROY_DIRECTION` decoded as an abort | `serverbound::keep` rewrites the action before azalea decodes it and drops the two azalea cannot represent (reader task in `java/io.rs`); unit test decodes all nine |
| Login, Respawn | previous game mode VarInt, not i8 | found 2026-11-03 | acacia's `Login`, `Respawn` |
| LevelParticles layout | particle first, three max speeds, VarInt count, randomization | found 2026-11-04 | acacia's `LevelParticles` |
| Chunk section, second short | wrote 0; vanilla's `LevelChunkSection.write` writes `fluidCount`, the number of states with a non-empty fluid state (water, lava, waterlogged, kelp, seagrass, bubble columns), not a ticking count | javap of `LevelChunkSection.read/write/recalcBlockCounts` and `BlockCounter` | `chunks/encode.rs` counts `props::FLUID` states; `check_tests` compares both counts with the contents |
| Heightmaps | sent OCEAN_FLOOR (`Usage.LIVE_WORLD`); `ClientboundLevelChunkPacketData` filters on `sendToClient`, so vanilla sends WORLD_SURFACE, MOTION_BLOCKING and MOTION_BLOCKING_NO_LEAVES only | javap of `Heightmap$Types` and the packet data constructor | `chunks/heightmap.rs` sends the three; test pins the wire ids 1, 4, 5 |
| PlayerInfoUpdate (latent) | azalea's write skips `update_list_order` and `update_hat`, shifting every later entry | javap of `Action` lambdas (eight writers in order) | acacia's `PlayerInfoUpdate` (`players.rs`); `ported_player_tests` pins all eight actions |
| Animate | azalea's `AnimationAction` is the pre-26.1 numbering (swing 0, hurt 1, wake up 2, off-hand 3, crit 4, magic crit 5). `ClientboundAnimatePacket` has only WAKE_UP 0, CRITICAL_HIT 1, MAGIC_CRITICAL_HIT 2; a swing was wire 0 (a wake-up), a crit wire 4 (unknown), so other players' swings and crits never showed | javap constants of `ClientboundAnimatePacket`; the swing is `ClientboundSwingAnimationPacket` | acacia's `Animate` for the three actions (`combat::animate`); acacia is right |
| SwingAnimation | azalea's `ClientboundSwingAnimation` writes the entity id as a 4-byte int (no `#[var]`); vanilla is VarInt, hand VarInt, `SwingAnimation` (type VarInt, duration VarInt) | javap of `ClientboundSwingAnimationPacket`, `SwingAnimation.STREAM_CODEC`, `SwingAnimationType.STREAM_CODEC` | `entities/packets.rs` `swing`: acacia has the id (`ids::play::clientbound::SWING_ANIMATION`) but no body, so a three-field `Wire` struct there; main hand, whack, 6 ticks; frame pinned in `ported_entity_tests` |
| RelativeMovements (latent) | azalea writes the bitset least-significant byte first; `Relative.SET_STREAM_CODEC` is a big-endian int, bit = ordinal | javap of `Relative` | acacia's `PlayerPosition` (`relatives: i32`); `ported_tests_hand` pins the bytes |
| Serverbound chat (robustness) | azalea decodes signed chat strictly (fixed 256-byte signatures, `Vec` of signatures, 3-byte bitset); a drift ends the session at the reader | javap of `ServerboundChatCommandSignedPacket`, `ServerboundChatPacket`, `ArgumentSignatures`, `LastSeenMessages$Update`, `MessageSignature`, `RemoteChatSession$Data` | acacia's `SignedChat`, `ChatCommandSigned`, `ChatSessionUpdate` decode the vanilla layout (`java/play_in.rs`, with the codecs' caps); a bad frame is logged and dropped, never fatal. The hand parser (`java/signed_chat.rs`) is gone; its cases are in `java/play_in/tests.rs` |
| Lore component | no cap; `ItemLore.STREAM_CODEC` is `list(256)`, so a longer lore fails the client's decode | javap of `ItemLore` | `items/components.rs` stops at 256 lines |
| Form custom payload | no size guard; the client's `DiscardedPayload.codec(id, 1048576)` rejects a longer body | javap of `ClientboundCustomPayloadPacket` | `forms::payload` sends a close instead of an oversize form |

| MoveVehicle (serverbound) | azalea's struct lacks the trailing on-ground bool | javap of `ServerboundMoveVehiclePacket`: `PositionAndRotation` (Vec3 as three doubles, yRot, xRot) then `ByteBufCodecs.BOOL`. azalea reads position and look and fails on the leftover byte, which would end the session at the reader on the first tick of every boat ride | `serverbound::drop_vehicle_ground_flag` cuts the last byte before azalea decodes; unit test builds the vanilla frame by hand; the probe's `ride.rs` also writes it by hand |

Latent, not reachable from the bridge today:

- `SoundSource` lacks vanilla's `UI` (10); `Animate` has a `Hurt` (1) vanilla no longer has. Neither is sent.

## acacia-java-proto gaps (rev e6b7e4a)

The chunk, block and world packets are acacia's (`java/ported.rs`); outputs were byte-identical to the previous
writers on every case tried (whole chunk packets with palettes of every width, light, heightmaps, all 26.3 particle kinds).
Open items, to fix in acacia:

- Fixed (acacia `java/server-play2`): `Tag` strings are modified UTF-8 (`writeUTF`: NUL as C0 80, supplementary characters
  as two three-byte surrogates), tested against vanilla bytes there and against simdnbt in `chunks/nbt_packets.rs`.
  Block entity NBT is built as `Tag`s (`chunks/blockentity.rs`, `banner.rs`); `text.rs` and its token patching are gone.
- No codec for `ChunksBiomes` (id only); the bridge does not send it. No inbound `ChunkBatchReceived` use either.
- `Widths::BLOCK_STATES_26_3` is a constant 16; the bridge asserts 35723 states in a test.
- `BlockEntity` writes an empty tag as TAG_End; azalea wrote an empty compound. Same decode, not hit by the bridge.

## Entity packets on acacia-java-proto (rev e6b7e4a)

`AddEntity`, `RemoveEntities`, `SetEntityData` (all serializers the bridge uses), `EntityPositionSync`, `RotateHead`,
`SetEntityMotion`, `EntityEvent`, `Animate`, `HurtAnimation`, `TakeItemEntity`, `SetEquipment`, `UpdateMobEffect`,
`RemoveMobEffect`, `UpdateAttributes` and `PlayerInfoUpdate`/`Remove` are acacia's (`entities/packets.rs`, `java/ported.rs`);
`MoveEntity*`, `TeleportEntity` and `DamageEvent` are in the seam but not sent. Serverbound `Interact`, `Attack`,
`Punch`, `UseItem`, `SetCarriedItem` and `PickItemFromEntity` are decoded by acacia in the reader task
(`java/entity_in.rs`) before azalea sees the frame. Full frames, id included, equal azalea's in `ported_entity_tests`,
`ported_player_tests` and `status::effects`, except where noted. Open items:

- Entity data names with NUL or emoji are acacia's like any other (the `Tag` gap above is fixed; no azalea fallback).
- A plain name is not byte-identical: azalea writes `{text: "Rex"}`, acacia the string tag vanilla's
  `tryCollapseToString` writes. The client's codec reads both; acacia's reader gives the same component for each.
- Item stacks everywhere (entity data, equipment, frames, windows, offers): acacia's `Components` types name, lore,
  damage, enchantments, dye, map id, potion, stew, books, trim, profile, attribute modifiers and banner patterns. Those
  are every component the bridge sets, and `items::components::apply` now builds acacia's `ItemStack` directly (it was
  azalea's, converted through its bytes). See "Containers, items, HUD, chat" below for the checks against azalea.
- No `ClientboundSwingAnimationPacket` body (see the mismatch table).

## Containers, items, HUD, chat, commands and scoreboards on acacia-java-proto (rev e6b7e4a)

Clientbound: `OpenScreen`, `ContainerSetContent`/`SetSlot`/`SetData`, `ContainerClose`, `SetCursorItem`, `SetHeldSlot`,
`MerchantOffers` (price components as typed `Components`), `SetHealth`, `SetExperience`, `BossEvent`, the three title
texts, `SetTitlesAnimation`, `ClearTitles`, `SystemChat`, `Commands` (acacia's node list replaced `commands/tree.rs`'s
hand encoder), `SetObjective`, `SetScore`, `ResetScore`, `SetDisplayObjective`, and every item stack (typed components,
`items/`). Serverbound, decoded in the reader task (`java/play_in.rs`): `ContainerClick`, `ContainerButtonClick`,
`ContainerClose`, `SelectTrade`, `SetBeacon`, `EditBook`, `RenameItem`, `Chat`, `ChatCommand`, `ChatCommandSigned`,
`ChatSessionUpdate`, `ChatAck`. Not sent by the bridge (Bedrock has no source): `PlaceGhostRecipe`, `PlayerChat`,
`DisguisedChat`, `DeleteChat`, `TabList`, `SetPlayerTeam`, `SetPlayerInventory`. `UpdateRecipes` stays azalea's.

Checks (`java/ported_play_tests.rs`, `items/azalea_tests.rs`, `java/play_in/tests.rs`, `commands/tree/tests.rs`): every frame,
packet id included, equals what azalea wrote on master, except the forms below. Hand-reader tests (`hud/wire_tests.rs`,
`items/wire_tests.rs`) still read acacia's bytes the way vanilla's codecs do.

Verdicts where they differ:

| Item | Verdict | Evidence / handling |
|---|---|---|
| `FilterMask::Partially` | acacia wrong, fixed in `java/server-play2` | vanilla's `FilterMask.STREAM_CODEC` dispatches on `Type` (VarInt) and writes `ByteBufCodecs.BIT_SET` for partial masks, which is `BitSet.toByteArray()` as a byte array (VarInt byte count, little-endian bytes: javap of `ByteBufCodecs$15`); acacia writes a VarInt-prefixed long array. Unused: the bridge never sends `PlayerChat`. Fix in acacia before anyone does |
| `SetExperience` field order | acacia right | javap `ClientboundSetExperiencePacket.write`: progress float, level VarInt, total VarInt (the Java constructor takes total before level) |
| `HashedStack::of` | limited, unused | hashes only max stack size, max damage, damage, unbreakable, custom name (plain) and enchantments. The bridge never compares hashes: every click resends the window (`WindowSync::resend`), so prediction, anvil and trade screens do not depend on it |
| Text components | not byte-identical, same component | azalea writes `{text: ..}`, acacia vanilla's collapsed string tag (`tryCollapseToString`); both decode to one component. Legacy `§` codes: azalea left them in the text for the client's font, `text::legacy` turns them into styles (`legacy_codes_become_the_styles_the_client_draws`) |
| Modified UTF-8 | acacia wrong (`Tag`) | a chat line, title, boss name, score, container title, item name, lore or book page with NUL or a supplementary character (emoji) needs `DataOutput.writeUTF` bytes. Fixed in acacia `java/server-play2` (`Tag`'s string writer); the bridge's token patching (`text.rs`) was deleted |
| Several components on one stack | same set, other order | acacia writes the patch sorted by component id, azalea in map order; vanilla reads a map. Compared as decoded stacks (`every_stack_decodes_to_what_azalea_wrote`); every single-component stack is byte for byte azalea's |
| Enchantment order | now by id | azalea held them in a `HashMap`, so the order was arbitrary |
| Offer with an unmapped result | now skipped | azalea wrote an empty stack, which the client's non-optional `ItemStack` codec rejects |
| Registry ids | agree | azalea's potion, mob effect and menu numbering against acacia's registries (`azalea_and_acacia_number_*_alike` tests) |

Gaps in acacia: `PlaceGhostRecipe` keeps its display as raw bytes (unused). `UpdateRecipes` (items only), `SwingAnimation`
and `ClientCommand` are in `server/play/session.rs`; azalea is out of the bridge crate entirely (registries, types, auth and
the oracle tests that compared frames with azalea's are gone; hand-built vanilla-layout frames replace them). It is gone
from the repo: the probe (java_probe, record_config) is `crates/acacia-java-probe`, on acacia-java-client.

Play packets moved off azalea in `play-rest`: `java/control_in.rs` decodes movement, input, abilities, vehicle, block action,
plugin message and client command frames; `java/framed.rs` is the play transport. Where azalea disagreed: `PlayerAction`
numbering (azalea lacks `CHANGE_DESTROY_DIRECTION`, vanilla wins), `MoveVehicle` on-ground byte (vanilla), unstyled text
collapsed to a string tag in `Disconnect` and entity names (vanilla, azalea writes `{text}`).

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
| CustomPayload | OK | `CustomPacketPayload.codec`: identifier, then the body (an unregistered type is `DiscardedPayload.codec(id, 1048576)`, the rest of the frame, at most 1 MiB; the mod registers `acacia_bridge:form` with a codec that reads the rest as UTF-8). Test: `forms::tests` |
| Disconnect | OK | component as nameless NBT (`TRUSTED_CONTEXT_FREE_STREAM_CODEC`); azalea writes a compound, which the codec accepts |
| EntityEvent | OK | int entity id, byte event |
| EntityPositionSync | OK | VarInt id, PositionPath (VarInt type + 3 doubles, stepped list not sent), float yRot, float xRot, bool; azalea `LookDirection` is y_rot then x_rot |
| ForgetLevelChunk | fixed | see above |
| GameEvent | OK | byte, float; ids 0..13 listed in vanilla `Type` match azalea |
| HurtAnimation | OK | VarInt id, float |
| KeepAlive | OK | long |
| LevelChunkWithLight | fixed, section buffer verified | int x, int z; heightmaps map (VarInt size, `Heightmap.Types` VarInt, long array); section bytes; block entity list (packed xz byte, short y, type VarInt, optional compound); light data: four BitSets (VarInt byte count, little-endian bytes), two lists of 2048-byte arrays. Heightmap type order matches. The section buffer (`chunks/encode.rs`) is checked against an independent reader, see "Chunk section buffer" below |
| LevelEvent | OK | int, BlockPos, int, bool |
| LevelParticles | fixed | see above |
| LightUpdate | OK | VarInt x, VarInt z, light data as above |
| OpenScreen | OK | container id VarInt, menu registry VarInt, component |
| PlayerInfoRemove | OK | list of UUID |
| PlayerInfoUpdate | fixed (hand-written) | action set byte (`writeFixedBitSet(8)`, bit = ordinal); per entry UUID, then each selected action in `Action` order: name (16) and properties, nullable chat session, VarInt game mode, bool listed, VarInt latency, nullable component, VarInt list order, bool hat |
| PlayerPosition | fixed (hand-written) | VarInt id, pos, delta, yRot, xRot, relative flags as a big-endian int (bit = `Relative` ordinal) |
| RemoveEntities | OK | VarInt list |
| RotateHead | OK | VarInt, byte |
| SectionBlocksUpdate | OK | `SectionPos` long (azalea packs it the same way), VarInt count, VarLong `state << 12 \| x << 8 \| z << 4 \| y`; no light flag in 26.3 |
| SetChunkCacheCenter | OK | 2 VarInts |
| SetCursorItem | OK | optional stack |
| SetEntityData | OK, indices and codecs verified | index byte, serializer VarInt, value, 0xFF end. Serializer ids all agree. Values used: byte, int (VarInt), float, bool, optional component, pose (VarInt; 18 poses in the same order), item stack, rotations (3 floats), direction (3D data value), cat and wolf variants (`holderRegistry`: plain registry VarInt), painting variant (`holder`: id + 1, added by `paintings.rs`), villager data (type, profession registry VarInt; level VarInt). Every field index the bridge writes was recomputed from the vanilla classes (static `defineId` order down the superclass chain, 26.3): entity 0 flags, 2 name, 3 name visible, 6 pose; living 9 health (float); mob 15; ageable 16 baby; sheep 18 byte; wolf 18 flags, 21 collar (INT), 23 variant; cat 18 flags, 20 variant, 23 collar; horse 19 INT; rabbit 18 INT; villager 19; zombie villager 20; armor stand 15 flags, 16 head pose; item entity 8; painting 8 direction, 9 variant; player 16 skin parts. All match. Test: `entities/wire_tests.rs` |
| SetEntityMotion | OK | VarInt, LpVec3 |
| SetEquipment | OK | VarInt id, per slot byte (ordinal; bit 7 = more follow) + optional stack. Slot order MAINHAND 0 .. SADDLE 7 matches; the bridge sends SADDLE (7) from Bedrock's saddled flag, since `AbstractHorse.getControllingPassenger` (javap) needs `isSaddled()` to let the client steer |
| SetPassengers | OK | VarInt vehicle, `writeVarIntArray` (VarInt count, VarInts); javap `ClientboundSetPassengersPacket.write` |
| MoveVehicle (clientbound) | OK | `PositionAndRotation` only (Vec3 doubles, yRot, xRot), no flag; javap `ClientboundMoveVehiclePacket` |
| SetExperience | OK | float, VarInt, VarInt |
| SetHealth | OK | float, VarInt food, float |
| SetHeldSlot | OK | VarInt |
| SetTime | OK | long game time; map (VarInt size; world clock registry VarInt; `ClockNetworkState` VarLong ticks, float partial, float rate) |
| Sound | OK | holder (VarInt id + 1, 0 = inline), source VarInt (0..9 match), 3 ints, 2 floats, long seed |
| SoundEntity | OK | holder, source, VarInt entity id, 2 floats, long |
| SystemChat | OK | component, bool |
| UpdateRecipes | OK | map of property set key to item list; stonecutter list of (ingredient, slot display) |
| UpdateMobEffect | OK | entity VarInt, `MobEffect.STREAM_CODEC` (`holderRegistry`: plain registry VarInt; ids agree with `reports/registries.json`), amplifier VarInt, duration VarInt, flags byte (ambient 1, visible 2, show icon 4, blend 8). `status::effects` test pins the bytes |
| RemoveMobEffect | OK | entity VarInt, effect registry VarInt |
| UpdateAttributes | OK | entity VarInt, list of snapshots: attribute (`holderRegistry`), double base, VarInt count of modifiers (identifier, double amount, operation VarInt: add_value 0, add_multiplied_base 1, add_multiplied_total 2). `status::attributes` test |
| SetDefaultSpawnPosition | OK | `RespawnData.STREAM_CODEC`: `GlobalPos` (dimension identifier, block position long), float yaw, float pitch |
| TakeItemEntity | OK | three VarInts: item, collector, amount |
| MapItemData | hand-written | map id VarInt, byte scale, bool locked, optional decoration list (`MapDecorationType` registry VarInt, bytes x y rotation, optional name: bool + `ComponentSerialization.OPTIONAL_STREAM_CODEC` NBT, filled from Bedrock's labels), optional patch (width, height, x, y bytes, VarInt-prefixed colours; a lone 0 byte for none). azalea's `DecorationType` ends at `red_x` (26) where the 26.3 registry has 40 entries, so `maps/mod.rs` writes the frame; the probe's `map_frame` reads it back independently |
| Entity data, item frame | OK | `HangingEntity.DATA_DIRECTION` 8, then `ItemFrame.DATA_ITEM` (`EntityDataSerializers.ITEM_STACK`) 9 and `DATA_ROTATION` (INT, eighths of a turn) 10; `ClientboundAddEntity` data = `Direction.get3DDataValue`; `BlockAttachedEntity.setPos` floors the position to the block, so the spawn position is the block's centre. Test: `entities/frames.rs` |
| SetScore, number format | OK | `ClientboundSetScorePacket.STREAM_CODEC`: owner, objective, VarInt score, `TRUSTED_OPTIONAL_STREAM_CODEC` display, `NumberFormatTypes.OPTIONAL_STREAM_CODEC` (bool present, format type VarInt, data; Fixed is a component). azalea's `Option<NumberFormat>` writes exactly that; only `SetObjective` omits the presence byte (see DESIGN, Scoreboard). Test: `hud/board/tests.rs` |
| Entity data, player | OK | `LivingEntity`: 8 flags, 9 health, 10 effect particles (list of particle options; `entity_effect` is an ARGB int), 11 effect ambience; `Avatar`: 15 main hand, 16 skin parts; `Player`: 17 absorption, 18 score |
| Item stacks (everywhere) | OK, one cap added | count VarInt, item registry VarInt, patch (VarInt added, VarInt removed, entries). Components the bridge sets, each against its `DataComponents` lambda and codec class: custom name (`ComponentSerialization.STREAM_CODEC`), damage and max damage (VAR_INT), dyed colour (`DyedItemColor`: `ByteBufCodecs.INT`, four bytes), glint override (BOOL), enchantments and stored enchantments (`ItemEnchantments`: map of holder registry VarInt to VarInt), lore (`list(256)` of components, now capped), banner patterns (`BannerPatternLayers`: list of holder id + 1 and `DyeColor` VarInt); component ids agree with the registry. Test: `items/wire_tests.rs` |

Login and configuration (all exercised by every real-client join):

| Packet | Verdict | Evidence |
|---|---|---|
| LoginDisconnect | OK | JSON string (`ByteBufCodecs.lenientJson`) |
| LoginFinished | OK | game profile, session UUID |
| LoginCompression | OK | VarInt |
| SelectKnownPacks, FinishConfiguration | OK | list of known packs / empty |
| config.bin replay | n/a | raw frames recorded from a vanilla 26.3 server |

Handshake, status, login and configuration run on acacia-java-proto's `server` module (`java/framed.rs`; play stays on azalea). Its layouts were diffed against azalea by driving the bridge with azalea clients (`java/login.rs` and `java/config.rs` tests): no mismatch. Gap: acacia exports `PROTOCOL_VERSION` but not `VERSION_NAME`, so `framed.rs` carries it.

## Serverbound packets the bridge reads

| Packet | Verdict | Evidence |
|---|---|---|
| AcceptTeleportation | OK | VarInt, Vec3, two floats |
| Attack | OK | VarInt entity id; exists in 26.3 |
| Chat | OK, acacia's `SignedChat` | string(256), instant (long millis), salt long, optional signature (bool + 256 bytes), `LastSeenMessages.Update` (VarInt offset, `fixedBitSet(20)` = 3 bytes, checksum byte). Only the text is used |
| ChatCommand / ChatCommandSigned | OK, acacia's | command string(32767) / plus instant, salt, `ArgumentSignatures` (`list(8)` of string(16) + 256-byte signature), last-seen update. Only the command is used |
| ChatSessionUpdate | OK, acacia's, ignored | UUID, expiry instant, key (at most 512 bytes), key signature (at most 4096), VarInt-prefixed. Sent by a client with Mojang profile keys; the bridge has no use for it |
| ChatAck | OK, acacia's, ignored | VarInt |
| ClientCommand | OK | VarInt enum, PerformRespawn 0 |
| ContainerButtonClick | OK | 2 VarInts |
| ContainerClick | OK | container id, state id, short slot, byte button, VarInt input type (Pickup .. PickupAll same order), changed-slot map, hashed carried stack (item, count, added hashes, removed ids) |
| ContainerClose | OK | VarInt |
| CustomPayload | OK | same codec; serverbound limit is `DiscardedPayload.codec(id, 32767)`, which the mod's replies are far under. The client's `minecraft:brand` is a serverbound configuration payload that azalea decodes the same way (every real-client join passes it) |
| Interact | OK | VarInt id, hand VarInt, LpVec3, bool |
| MovePlayerPos / PosRot / Rot | OK | doubles, floats, flags byte (on ground bit 0, horizontal collision bit 1) |
| PlayerAbilities | OK | byte, flying = 2 |
| PaddleBoat | OK, ignored | two bools (left, right); the keys already arrive in `PlayerInput` and acacia derives its own paddles from them |
| UseItem | OK | hand VarInt, VarInt sequence, yRot float, xRot float (javap `ServerboundUseItemPacket`) |
| MoveVehicle | fixed | see above |
| PlayerAction | fixed | see above |
| PlayerCommand | OK | VarInt id, VarInt enum (same order), VarInt data |
| PlayerInput | OK | byte, forward 1 .. sprint 64 |
| Punch | OK | empty; exists in 26.3 (id 46) |
| RenameItem | OK | string |
| SetCarriedItem | OK | short |
| UseItemOn | OK | hand VarInt, block hit (BlockPos, direction VarInt, 3 floats, inside bool, world border bool), VarInt sequence |

## Chunk section buffer

`chunks/encode.rs` builds the section bytes by hand. `chunks/check.rs` and `check_packet.rs` read them back the way
vanilla does, written from the javap'd classes and sharing no code with the encoder or azalea (`wirecheck` in the
library; the probe runs it on every chunk frame and prints `BAD chunk`). What was checked:

- Section: short non-empty block count (`!isAir`: air, cave_air, void_air excluded), short fluid count, blocks
  container, biomes container. Both counts are compared with the contents.
- `Strategy$1` (blocks) `getConfigurationForBitCount`: 0 is single value, 1..4 all allocate 4-bit linear storage
  (so the writer must write 4, never 1..3), 5..8 hash-map palettes (same wire form as linear), above 8 the global
  palette at `ceillog2(registry size)` bits. `Strategy$2` (biomes): 0, then 1, 2, 3 linear, above 3 global. A bits
  byte that differs from what the client allocates is rejected by the reader. Block states: 35723 in
  `reports/blocks.json`, so 16 bits; biomes: the recorded registry size.
- Palette: single value VarInt id with no longs; linear and hash-map VarInt count then VarInt ids (at most `1 << bits`,
  distinct); global writes no palette. Storage: `SimpleBitStorage`, `64 / bits` values per long, none straddling,
  `ceil(entries / perLong)` longs with no length prefix (`writeFixedSizeLongArray`), unused high bits zero. Entry order
  `y << 8 | z << 4 | x` for blocks, `y << 4 | z << 2 | x` for biomes.
- Heightmaps: only the `Usage.CLIENT` types (1, 4, 5); `ceillog2(height + 1)` bits, 256 entries, one above the
  highest matching block from the world bottom; recomputed by a naive top-down scan in the test.
- Light: four `BitSet`s as `toByteArray` (no trailing zero byte), array count equals set bits, 2048 bytes each, set and
  empty disjoint, bit 0 below the world and the last above it.
- Block entities: packed xz byte, short y, VarInt type, nameless compound (skipped, structure only).

Tests (`chunks/check_tests.rs`) drive the encoder over palette sizes 1..1000 for blocks and 1..64 for biomes, mixed
air/fluid sections, and a whole packet written by azalea; the reader itself is checked on hand-built bytes and on
frames the client would misread.

## Not verifiable here

- Only the real client renders a chunk: the reader proves the bytes follow vanilla's rules, not that every state id
  in the Bedrock-to-Java mapping is the right block (that is acacia-anvil's job).
- `ChatSessionUpdate` and signed chat from a client with real profile keys were checked against the codecs only; the
  headless client runs offline and never sends them.
- Biome registry size is only known to the bridge (recorded config); the probe's reader accepts any global biome width
  above 3 bits, the unit tests pin 65 entries.
- Registry numbers come from `reports/registries.json` for the 26.3 server; if the jar and the report ever disagree,
  `tools/qa-sounds.py` does the same comparison against the client's own registration order for sounds.
- `tools/qa-shots.sh protocol` (real client, 2026-11-05) passed: seven particle commands, a teleport west and back,
  client log clean, still in the world. The shots show no visible particles, so colour and scale are unchecked;
  the check proves no disconnect, not appearance. The negative-x forget is covered by the unit test only.
- `tools/qa-shots.sh status` (2026-11-05) passed on the real client with all of the packets above; shots read.
- Real-client pass after the 2026-11-05 chunk, heightmap, hand-frame and chat-filter changes: `SCENE=1 tools/qa-shots.sh
  world forms chat protocol ents` all PASS (terrain lit, place and break, forms, chat, particles, entities, client
  logs clean), and `tools/smoke.sh` read 153 chunk frames through the independent reader with no `BAD chunk`. The flat
  scene only exercises small palettes (uniform and a few states); the 17..1000-state and global-palette paths are
  covered by the unit tests, not by a real client. `PlayerInfoUpdate` list order/hat and non-zero relative flags are
  never sent live, so they are unit-tested only. A fresh worktree's `mod/run/options.txt` needs
  `onboardAccessibility:false` or every shot shows the welcome screen.

## Jar oracle (2026-12-16)

The 26.3 client jar's own `GameProtocols` codecs, driven by `tools/jar-oracle.sh` (`tools/jar-oracle/FrameOracle.java`
with the vanilla data-pack registries and bound item components), decode a frame, require no trailing bytes and
re-encode it. `ACACIA_BRIDGE_FRAME_TAP=<file>` makes the bridge (live) and its unit tests append every outgoing frame.
- Ids: all 213 play ids (both directions) in acacia-java-proto's `ids.rs` equal the jar's registration order,
  including `level_chunk_with_light`, `light_update`, `forget_level_chunk`, `chunks_biomes`. Login, configuration and
  status ids were not compared.
- Layouts: about 6200 frames of 60 packet kinds (unit tests, `tools/smoke.sh` with a scene, and qa-shots `world forms
  dim chat containers fight protocol ents sounds hud board brewing trade beacon status mapdeco paintings stands fxothers
  ride ridecart elytra mapask`) decode with no error and no trailing bytes. Re-encodes differ only in compound or set
  order, and the mod's own `acacia_bridge:form` payload (the jar has no codec for it). The seven kinds no scenario sends
  (`animate`, `container_close`, `forget_level_chunk`, `player_info_remove`, `set_entity_motion`, `take_item_entity`,
  `update_recipes`) are pinned in `java/frame_samples.rs`. `tools/frame-audit.sh` reruns the unit-test half.
- `data/max_damage.tsv`: `tools/gen-max-damage.sh` regenerates it from the jar; all 84 rows were already identical.

## Jar-encoded values (2026-12-16, second pass)

`tools/jar-values.sh` has the jar encode packets from known values into `java/jar_values/*.txt`; the `jar_*` tests
assert them (`tools/jar-oracle/{Serverbound,Joining,Ids,Expected}.java`).

- Serverbound play (`jar_serverbound`): all 31 packets the reader decodes, every enum value of their action, face,
  hand and click fields, decode to the jar's values. No mismatch.
- Handshake, status, login, configuration (`jar_ids`, `jar_joining`): every id of every state equals the jar's (the
  four play `debug/*` names are `debug_*` in acacia); the bridge is driven by the jar's serverbound bytes; fixed
  replies equal the jar's; status response, custom query, login finished and every configuration frame (config.bin
  included) decode in `tools/frame-audit.sh` (the custom query re-encodes without its data, which vanilla's codec
  discards). No mismatch.
- Clientbound values (`jar_e2e`: acacia-testserver → whole bridge → a Java connection, frames byte for byte the jar's):
  entity ids, spawn, moves, head yaw, metadata (sheep, wolf, villager, item), equipment, removal, knockback, a block
  update and a section update, two inventory slots, a chest screen and its contents, a position correction.

| Mismatch | Evidence | Fix |
|---|---|---|
| Mob or vehicle looking up was sent looking straight down | acacia reads Bedrock's byte angles as 0..360; `LookDirection` clamped 315 to 90 | wrapped to ±180 before the clamp (`jtypes.rs`); `jar_e2e/entities.rs` |
| Tamed wolf and cat collars always white | the bridge read `color_2` as an int; a live BDS 1.26.52 sends the dye in `color` as a byte (14 after `on_tame`), `color_2` 0 | `m.color()` (`entities/metadata.rs`); `jar_e2e/entities.rs` |

Not checked: values of the other clientbound packets (effects, sounds, particles, HUD, chat, scoreboard, maps, chunks,
paintings, frames, rides, trades); components on item stacks beyond count; the yaw of a mob arrives as 0..360 (the same
direction); the Bedrock-to-Java name tables are compared only for the entries above; packets the bridge never sends.
