# acacia-java-bridge design

Play Bedrock servers in the Java Edition client. A Fabric mod signs in Bedrock accounts and starts a local
Rust bridge. The bridge is a localhost Java server on one side and an acacia Bedrock client on the other.

Decisions settled with the user on 2026-11-03. Library research: `/srv/agents/work/acacia/research/java-bridge-libs.md`.

## Shape

```
Java 26.3 client ──Java protocol 777 (127.0.0.1:<port>)──► bridge (Rust) ──acacia-client──► Bedrock server
  └ Fabric mod: accounts, spawn bridge, extras over a plugin channel
```

## Decisions

| Area | Choice | Why |
|---|---|---|
| Architecture | Translation in the Rust bridge; the client joins it as a normal server | Mod stays thin and survives Java updates; translation sits next to acacia's world and physics |
| Client | Fabric, Java 26.3 only | Matches Bedrock 26.50 (acacia's version); one version, like acacia |
| Accounts | Saved list, one at a time; acacia-auth device code, the mod shows the code | acacia-auth already caches tokens per account |
| Shipping | Mod downloads the platform binary from GitHub releases on first run, checks SHA-256 | Small jar; mod version pins bridge version |
| Repo | Separate repo; acacia crates by git rev | Acacia keeps Java as a non-goal; bumps are deliberate |
| Licence | MIT only | Matches acacia. ViaBedrock (GPL) is a test oracle, never shipped |
| Java protocol | azalea-protocol/-buf/-registry/-block at a pinned commit on azalea's `26.3` branch; own server state machine | Only maintained MIT crate on 26.3. Pumpkin (GPL) is read as reference only |
| Movement | Java key state → acacia Bedrock physics; correct the client only past a drift threshold | Bedrock-exact movement, no anticheat flags. ViaBedrock trusts Java positions instead |
| Mappings | Blocks/biomes from acacia-anvil (Geyser, MIT); items, entities, sounds inverted from GeyserMC/mappings at build time | Geyser maps Java → Bedrock and is many-to-one; see Mappings |

## Bridge process

- Started by the mod: `acacia-java-bridge --account <id> --server <host:port> --listen 127.0.0.1:0`. Prints the
  bound port as one JSON line on stdout; the mod then connects the client to it. Exits when the Java connection
  closes. Device-code prompts and errors are JSON lines too (the mod's only interface to it).
- Tokens live in acacia-auth's `FileTokenCache` under the mod's config dir, one file per account.
- One Bedrock connection per bridge process. The Bedrock side connects first; the Java login completes only
  once the Bedrock player has spawned, so `StartGame` data is known before Java's configuration phase.

## Java side (protocol 777)

- States: handshake → login (offline mode, no encryption, compression on) → configuration → play.
- Configuration: offer known pack `minecraft:core` 26.3, then replay `data/config.bin`: a vanilla 26.3 server's
  registries (ids only), tags and features, recorded by `examples/record_config.rs`. Network ids of registry
  entries (dimension type, biomes) are looked up in that recording.
- azalea's encoding is checked against the 26.3 jar (`javap` on the unobfuscated classes). Where it differs,
  `java/packets.rs` writes the packet itself (Login: optional game mode is a VarInt, not an i8).
- Toolchain: azalea's `26.3` branch needs an old nightly (`rust-toolchain.toml`); newer ones fail or ICE.
- Play, per Java tick: `PlayerInput` (key byte) + rotation from move packets are latched; on `ClientTickEnd` the
  bridge feeds them to acacia's physics and sends one Bedrock `PlayerAuthInput`.
- Correction: if acacia's position differs from the client's by more than the threshold, send
  `SynchronizePlayerPosition` with rotation and velocity relative; drop client movement until the confirm.

## Translation modules

One module per concern, each Bedrock → Java and Java → Bedrock: `chunks`, `entities`, `players`, `chat`,
`blocks` (break/place), `inventory` (hotbar first), `movement`. Each owns its id tables and state.

## Mappings

- Blocks and biomes: acacia-anvil's `mapping` (Bedrock runtime id → Java state) and its light engine; chunk
  packets need sky and block light.
- Connection states (fences, walls, panes, stairs, redstone) collapse in Bedrock; recompute them from neighbours
  as acacia-anvil's fixups do, on the chunk and on each block update.
- Items, entities, sounds, particles: a build step inverts GeyserMC/mappings at a pinned commit; ties pick the
  closest-to-default Java form (anvil's rule). Gaps go in a hand table in `data/`.
- Oracle test: diff our tables against ViaBedrock's data and list disagreements; never ship its files.

## Milestones

1. **M0 join**: mod spawns bridge (local path), offline Bedrock to the acacia test BDS, Java client reaches play
   in a void world.
2. **M1 see**: chunks with light, player list, other players and mobs moving.
3. **M2 play**: movement via key state and correction, chat and commands, break and place, hotbar. First
   playable milestone.
4. **M3 accounts and shipping**: account screen with device code, binary download with SHA-256, release CI.
5. Later: inventory and containers, combat, health and hunger, forms (mod screen over the plugin channel),
   sounds and particles, dimensions, client physics patch (mixins) to cut rubber-banding.

## Testing

- `tools/smoke.sh`: builds, leases a BDS from acacia's `tools/bds-pool.sh`, runs the bridge and
  `examples/java_probe` (headless Java client) and prints the packets it got.
- `tools/client-shot.sh <png>`: the real modded client under Xvfb, quick-playing into the bridge, screenshotted.
  `mod/run/options.txt` must have the first-launch screens off (`onboardAccessibility:false`).
- Movement drift: record corrections per scenario (walk, jump, stairs, water, sneak edge); count must not grow.
