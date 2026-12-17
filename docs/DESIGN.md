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
| Java protocol | acacia-java-proto (codecs, registries); own server state machine. The headless test client (`crates/acacia-java-probe`) is built on acacia-java-client | Pumpkin (GPL) is read as reference only |
| Movement | Java key state → acacia Bedrock physics; correct the client only past a drift threshold | Bedrock-exact movement, no anticheat flags. ViaBedrock trusts Java positions instead |
| Mappings | Blocks/biomes from acacia-anvil (Geyser, MIT); items, entities, sounds inverted from GeyserMC/mappings at build time | Geyser maps Java → Bedrock and is many-to-one; see Mappings |

## Bridge process

- Started by the mod: `acacia-java-bridge --server <host:port> --account <id> --tokens <dir> --listen
  127.0.0.1:0` (or `--offline <name>`). Prints the bound port as one JSON line on stdout; the mod then connects
  the client to it. Exits when the Java connection closes. `--sign-in <id> --tokens <dir>` only signs in (the
  mod's "Add Account") and exits.
- stdout events (the mod's only interface): `device_code` {url, code, expires_in}, `signed_in` {name, xuid},
  `listening` {port}, `error` {message}. The environment carries `ACACIA_BRIDGE_TOKEN` (Security). A join signs in first when the account's tokens are missing or can no
  longer be refreshed.
- Tokens live in acacia-auth's `FileTokenCache` at `config/acacia_bridge/tokens/<id>.json`; account ids are
  UUIDs, the gamertag is kept in `config/acacia_bridge.properties` and refreshed on each sign-in.
- One Bedrock connection per bridge process. The Bedrock side connects first; the Java login completes only
  once the Bedrock player has spawned, so `StartGame` data is known before Java's configuration phase.
- The bot must be polled at all times: acacia stops reading the socket when undelivered events pile up, and
  RakNet times out after 10 s. `bedrock::keep_alive` pumps it until play starts.
- The play loop must never stall either: acacia runs missed ticks in a burst with the *current* controls, so a
  stall reads as movement drift. Java reads and writes run in their own tasks (`java/io.rs`); chunk lighting
  and encoding run on a worker thread (`chunks/worker.rs`), fed small batches by `chunks/feed.rs`.
- Play loop: every 50 ms, diff the bot's state into Java packets (time, tab list, entities, chunks).
- A Java `Respawn` gives the client a new, empty level: `java/level.rs` holds the per-level syncs, rebuilt on
  each respawn, and every chunk is sent again (without `ForgetLevelChunk`: its queued light clear can land
  after the resent light and leave the ground black). acacia's `auto_respawn` is off; Java's button respawns.
- Dimensions (`java/dimension.rs`): the bot's Bedrock dimension id picks the Java type (`acacia_anvil::dimension`:
  the nether is 16 sections in Java, 8 in Bedrock, padded with air; the End has sky light). Login lists all three
  levels and spawns in the current one. When `player.dimension` changes (and the position is real: leaving the
  End first names y 32767), the play loop sends a Respawn like a death does (`restart_level`); acacia runs the
  Bedrock loading-screen handshake itself. Chunks are held while the bot's dimension is not the client's, and
  each respawn bumps a chunk epoch so columns the worker built for the old level are dropped, not sent after it;
  the worker sends under the epoch lock and the `Respawn` is sent under it too, so no old-level packet follows it.
  While the bot's dimension differs from the client's, entity, time, movement and effect packets are held as well,
  so nothing for the new level overtakes its `Respawn`. Joining while the bot is in the Nether or End logs in
  straight into that level. The world clock follows the dimension type's default clock: overworld and End send
  theirs, the Nether (no clock, fixed time) only the game time.
  The client leaves its loading screen once the chunk under the player is rendered (`LevelLoadTracker`: the
  `WaitForLevelChunks` event after the `Respawn`, then that section compiled; it lets itself in after 30 s) and
  then sends `PlayerLoaded`. A 1-in-4 "stuck on Loading terrain" after returning to the overworld was slowness, not a
  hang: columns streamed in random order, so the player's own arrived late (8-11 s, over `qa-shots dim`'s 12 s).
  Columns now go nearest the player first (feed and worker), 2-6 s. `java/loadwatch.rs` logs the load time and,
  past 35 s (the client's own limit; `JAVA_BRIDGE_LOAD_RETRIES=0` to only log), sends the level again from the
  `Respawn`. A real hang never happened, so `JAVA_BRIDGE_TEST_SKIP_WAIT=<n>` injects one: the first n levels started
  after the first `PlayerLoaded` go out without `WaitForLevelChunks`, which strands the client on "Loading terrain..."
  for good (`WaitingForServer` has no timeout). `tools/qa-shots.sh loadretry` proves the recovery on the real client:
  stuck screen at 20 s, `client still loading waited_s=35 resend=true`, then `client loaded the level retries=1` and the
  Nether renders. `tools/dim-loop.sh` runs the probe's `dimloop` with a model of these conditions.
- Block actions (`blocks.rs`) borrow the bot until the server answers, so one runs nested in the loop; Java
  packets that arrive meanwhile are queued, then handled in order. The changed blocks go out before the
  `BlockChangedAck`, or the client reverts its prediction for a frame.

## Java side (protocol 777)

- States: handshake → login (offline mode, no encryption, compression on, token query before `LoginFinished`) → configuration → play.
- Configuration: offer known pack `minecraft:core` 26.3, then replay `data/config.bin`: a vanilla 26.3 server's
  registries (ids only), tags and features, recorded by `crates/acacia-java-probe/src/record_config.rs`. Network ids of registry
  entries (dimension type, biomes) are looked up in that recording.
- azalea's encoding is checked against the 26.3 jar (`javap` on the unobfuscated classes, down to the codec
  class). Where it differs, `java/packets.rs` and `java/particles.rs` write the packet itself (Login: optional game
  mode is a VarInt, not an i8; LevelParticles: particle first, three max speeds, VarInt count and a randomization
  type, plus vanilla's particle options; ForgetLevelChunk: azalea sign-extends x; all re-encoded in
  `Outgoing::from`), and `java/serverbound.rs` renumbers serverbound `PlayerAction` before azalea decodes it. The
  probe now decodes with acacia-java-proto, the crate the bridge writes with, so it reads back what the bridge wrote
  and cannot see a stale layout: `frames.rs` reads Login, Respawn, LevelParticles and MapItemData by hand (and
  `commands.rs` the command tree, `wirecheck` the chunks), and the real client (`tools/qa-shots.sh`) is the check for
  any other packet. A decode failure prints `UNDECODED`. The per-packet table is `docs/PROTOCOL_AUDIT.md`.
- Login sends `is_flat: true` always: Java darkens the sky below sea level otherwise, Bedrock never does.
- Toolchain: everything, the probe included, builds on stable; there is no azalea in the tree.
- Movement (`movement.rs`): `PlayerInput` keys, sprint commands, flying and rotation set acacia's controls;
  acacia's physics walks the Bedrock player on its own ticks. The client's positions are only compared.
- Correction: teleport the client to acacia's position when the two disagree by more than 0.6 blocks against
  every position in the other's last second (lag on either side), three polls in a row. Height counts 0.3 in that
  distance: Java and Bedrock jump arcs and water bobbing differ in phase by up to a block.
- Climbing: Bedrock climbs 0.2 a tick (acacia sets it after gravity); the 26.3 client sets 0.2 before gravity, so it
  steadies at 0.1176 and a long ladder or vine climb drifted up to 6 blocks raw. `ClimbSpeedMixin` (mod, only for the
  local player on a connection whose brand is `acacia-bridge`, sent by `java/config.rs`) replaces that 0.2 with
  (0.2 + gravity) / 0.98. Measured with `tools/phys-measure.sh` (raw max, corrections): ladder 5.9 / 1 -> 1.4 / 0,
  vines 5.9 / 1 -> 1.6 / 0. Scaffolding (jump climb) got worse with it (2.1 -> 5.0), so the mixin skips it; it stays at
  raw 2.1, 0 corrections.
- Elytra: `StartFallFlying` sets acacia's `controls.glide` (airborne with an elytra worn, else acacia clears it); other
  players' glide flag and pose were already mapped (`entities/metadata.rs`). A correction while gliding teleports the
  client with acacia's last per-tick velocity (`Drift::velocity`): at rest the client crawled and drifted again.
  `phys-measure.sh glide` (client drops from y 150, jump, then a rocket): glide starts on both sides and tracks within
  lag (raw mean 15.8 -> 3.1, corrections 7 -> 4).
  Rocket boost: BDS answers the use with a `MovementEffect` GLIDEBOOST (acacia logs `glide boost duration=44` and boosts
  its own simulation) and spawns a `fireworks_rocket` entity 50 ms later (measured 2026-11-07). The Java client
  predicts the boost only from a `FireworkRocketEntity` whose `DATA_ATTACHED_TO_TARGET` (entity data 9, `javap` on
  26.3) holds the rider's id; before, the bridge sent the rocket unattached and the client lagged the boost by about
  2 blocks per 250 ms until corrected (glide runs: 5-7 corrections, raw mean 3.4-7.8). `entities/metadata.rs`
  `attached_rider` now attaches the rocket to the player when BDS names the player in its owner/target metadata or the
  player glides within 4 blocks of it; BDS removing the rocket ends the boost. Measured 2026-11-08
  (`tools/glide-ab.sh <dir> 3`: paired `phys-measure.sh glide` runs, attach on vs `ACACIA_NO_ROCKET_ATTACH=1`): the
  `rocket attach` debug line (`entities`) shows BDS sets neither owner nor target metadata (both `None` in every
  spawn), so only the 4-block rule ever fires (dist 1.6-3.7). Per run, corrections / raw mean error (blocks), 3 runs
  each: with the velocity and slack fixes below, attach on 1,1,2 / 5.4,5.9,6.1; off 1,1,1 / 15.7,15.6,14.8. Before
  those fixes: on 3,5,3 / 4.2,4.0,3.4; off 6,4,3 / 11.5,4.7,2.6 (and 3,4,4 / 3.5,2.5,3.4 with only the velocity fix:
  no difference in corrections). So the attach is kept for position fidelity (the unboosted client falls ~10 blocks
  behind acacia between corrections); it does not cut the correction count, which the slack does.
- Glide-start correction (2026-11-10, `phys-measure.sh glide`, 3 runs each, no rocket-attach A/B): the wings open at the same
  moment on both sides (`client starts gliding` debug line vs the movement trace's glide flag), so the earlier "acacia opens
  0.2-0.3 s late" was wrong. The gap is in the fall before: the Bedrock `/tp` to y 150 corrects the client with `delta` zero
  (not gliding), so the client restarts its fall from rest while acacia is already falling; it trails by 0.4-0.5 s (10-20
  blocks) and glides from a different altitude and speed, which the glide-start correction then fixes. `teleport` now sends
  acacia's per-tick velocity whenever it is airborne, not only gliding, and `Drift::velocity` drops steps over 6 blocks (the
  teleport itself). Corrections / raw mean / raw max / err max: before 1,1,1 / 7.2,5.3,7.7 / 24.0,19.9,25.8 / 5.3,5.4,6.5;
  after 0,0,0 / 7.5,5.4,5.3 / 10.2,11.2,9.1 / 3.1,2.2,2.0. The raw mean is unchanged: the client still trails by its
  input latency; what went is the 20-block lag peak and the correction. (An intermediate version without the step cap gave
  a client 20 blocks AHEAD after the tp correction in one of two runs: velocity must never include the teleport step.)
  Boxes of the check: a loaded box (load 70+) makes runs slow, not different; Xvfb :97 is shared by sessions, so a run can
  die with "Couldn't find matching GLX visual" (rerun), and `UV_OFFLINE=1` keeps xkeys from hanging on a flaky network.
- Glide fixes (same measurement): `Drift::velocity` was the last two polls, which are the same position about half
  the time (polls run faster than acacia ticks), so a correction left the client at rest and it crawled (a client
  left at rest after a correction showed in the log; with attach off the corrections went 6,4,3 -> 3,4,4, a small
  and noisy change); now the shortest of the last three distinct steps. `Drift::limit` widens the limit
  to 1.5 ticks of travel while gliding (the client was 1.5 blocks "ahead" on every poll at 30 blocks/s):
  corrections 3-5 -> 1-2 per run. A real desync (the glide-start gap, tens of blocks) still corrects.
- Second player: `bedrock_walker` has `WALKER_GLIDE=1` and `tools/qa-elytra.sh` (`qa-shots.sh elytra`) gives it an
  elytra, then teleports it up so it glides. Run and read 2026-11-08: shots 1-2 show the grey wings on the back (chest
  slot) from behind; shots 3-5 (cropped and enlarged) show the walker leaning forward, legs trailing, wings spread
  (fall-flying pose); 3 is the first moment, still falling with the wings shut. The walker polls once a second, so
  it opens the wings up to a second after the tp and the script drops it 50 blocks up and far off to the side.
- Skull owners: BDS sends none. Checked 2026-11-10 (`PROBE_ARGS=skulls`, a temporary dump of every Skull block entity
  the bridge saw, all seven kinds incl. player head): keys are `BlockEntityVersion`, `DoingAnimation`, `MouthTickCount`,
  `Rotation`, `SkullType`, `id`, `x`, `y`, `z`; no `Owner` or profile. So player heads keep the default skin; reopen only
  if a BDS build or a pack adds an owner key. `SkullType` is -1 in every entry (chunk path and `BlockActorData` alike,
  rechecked 2026-11-12): current BDS has a block per kind, so the kind is already in the block and acacia-anvil maps
  each to the matching Java block (dump before `skull::retype`: skeleton, wither skeleton, zombie, player, creeper
  blocks at their own positions, `Rotation` set per placement). `skull::retype` is only a fallback for a server that
  fills `SkullType` >= 0.
- Animated faces: acacia already exposes the persona's animated face texture (`PlayerSkin::face`, frames stacked,
  `acacia-bot/src/state/skins.rs`). `skins/face.rs` now draws the first frame (box-filtered to 8x8) over the head's front
  face at 8,8 of the Java skin where it is not transparent. Unit-tested only: no animated-face skin was available to
  join with, so its placement on a real persona is unverified.

## Translation modules

One module per concern, each Bedrock → Java and Java → Bedrock: `chunks`, `entities`, `players`, `chat`,
`blocks` (break/place), `inventory` (hotbar first), `movement`. Each owns its id tables and state.

## Security

Threat model and findings: docs/SECURITY_REVIEW.md. The mechanisms:

- Login token. The mod makes 128 random bits per bridge run (`BridgeLink.begin`) and gives them to the child as
  `ACACIA_BRIDGE_TOKEN` (never argv). A join refuses to start without it (`Args::parse`). After Hello the bridge sends
  login query 1 `acacia_bridge:auth` whose data is the skin server's port as decimal text; the mod answers with the token
  and the bridge compares it in constant time (`java/auth.rs`). A missing, wrong or late answer drops that connection and
  the listener keeps waiting; the first valid login wins and the listener is then closed (`java::serve`). Status pings
  stay open. A vanilla client does not answer the query, so it cannot log in.
- Bridge session = `BridgeLink`. The mod answers the query only with a live session's token after `listening`
  (or, for a bridge started by hand as `tools/client-shot.sh` does, when `ACACIA_BRIDGE_TOKEN` is in the client's
  environment and `FabricLoader.isDevelopmentEnvironment()`: an installed client ignores the variable, so it never
  answers a foreign loopback server; `BridgeLink.handStartedToken`). The answer stores the skin port; every disconnect and `BridgeSession.stop()` clears
  it. Forms (`FormPayload`) and the skin exemption (`BridgeSkins`) work only while it is set.
  Proven on the real client (2026-11-08): `tools/token-check.sh dev|installed` runs the client against
  `tools/token-probe.py`, a fake loopback server that sends the auth query, with `ACACIA_BRIDGE_TOKEN` set in the
  client's environment: dev answered with the token, `-PnotDev` (the build rewrites Loom's launch.cfg to
  `fabric.development=false`, the only way: the loader applies that file over any `-D`) did not answer. Against the
  real bridge (token in env, started by hand) the not-dev client got "Failed to connect: Disconnected"
  (`CLIENT_GRADLE_ARGS=-PnotDev=1 tools/client-shot.sh`). An installed client gets its token only from the bridge it
  spawns: `GUI_JOIN=1 tools/client-shot.sh` (no token in the client's environment) clicked through server list ->
  Bedrock -> Join, the mod spawned the bridge and the world rendered. Not run: that GUI path as a not-dev client
  (the installer refuses a binary without a baked `bridge.sha256`, outside dev), so "installed" is the dev client
  minus the env token plus the not-dev answer check; the session branch does not look at the dev flag.
- Skins: URL must be `http://127.0.0.1:<that skin port>/acacia-skin/<16 hex>.png`; the profile needs exactly one
  `textures` property, unsigned. The skin server checks `Host`.
- The mod makes no HTTP requests for form images. Bridge to Bedrock server traffic is the only network use.
- `config/acacia_bridge/tokens` is created `rwx------` (`BridgeConfig.securedTokensDir`) and tightened if it exists.
- Installer: without the baked `bridge.sha256` the dev path is used only in a Fabric development environment, else it
  throws; downloads stop at 200 MiB or 10 minutes, with connect and response-header timeouts.
- Tests: `java/auth.rs` (token compare), `java/login.rs` (wrong tokens dropped, first right one wins), `forms.rs`
  (`safe_image`), `skins/server.rs` (Host). The Java side has no unit test setup; it is checked with
  `tools/qa-shots.sh forms skins`.

## Forms

Bedrock server forms (simple, modal, custom) show as a mod screen (`mod/.../forms/FormScreen`) over the plugin
channel `acacia_bridge:form`; `forms.rs` is the bridge end. The payload is one UTF-8 JSON object, no length prefix.

- Bridge → client: `{"op":"open","id","title","type":"simple"|"modal"|"custom", ...}`, or `{"op":"close"}` when the
  server withdraws its forms. Text carries `§` codes. `simple`: `content`, `items` in display order, each
  `button` {index, text, image} or `label`/`header` {text} or `divider`. `modal`: `content`, `yes`, `no`.
  `custom`: `items` of `label`, `header`, `divider`, `input` {text, placeholder, default}, `toggle` {text, default},
  `slider` {text, min, max, step, default}, `step_slider` and `dropdown` {text, options, default (index)}.
- Client → bridge: `{"id", "button": i}`, `{"id", "modal": bool}`, `{"id", "values": [...]}` (one per input
  element, in order: string, bool, number, option index) or `{"id", "close": true}` (Esc, or another screen taking
  over). The bridge types `values` by the form's defaults and answers with `Bot::answer_form_now`: no reading delay,
  the player's own.
- Forms already open when play starts are sent first. The mod acts on the channel only while connected to its own
  bridge (`BridgeLink.connected()`, see Security): a payload from any other server is dropped, and replies are
  not sent elsewhere. A vanilla client without the mod cannot join the bridge at all (login token, see Security).
- A form shown while another is open replaces it (the old one is closed).
- Button images (`FormImages`): only a Bedrock texture path is shown, mapped to the Java resource of the same name
  (`textures/items/x` -> `textures/item/x.png`, `textures/blocks/` -> `textures/block/`), grey square if Java has
  none. `forms.rs` `safe_image` drops everything else, so `http(s)://` button images are NOT fetched (nothing on the
  Java side makes network requests for a form; a bridge-side fetcher with SSRF limits would need an HTTP and image
  decoder dependency and was left out). Textures are released when the form screen closes.
  The render thread never waits. Image buttons are 28 px high.
- Scroll bar (`FormScrollBar`): shown when the form is taller than the screen; wheel, click on the track and drag.
- Test: `POOL=tools/bds-forms.sh PROBE_ARGS=form tools/smoke.sh` (BDS with a form pack; BDS logs `FORMTEST ...`
  answers); the real screens: `tools/qa-shots.sh forms`. `tools/bds-forms.sh` copies `tools/formtest-pack/scripts/main.js`
  over acacia's pack on each start (image and plain buttons, a form to Esc, then a sign and a banner).

## HUD

`src/hud/`, one `HudSync` per `LevelSync` (a fresh level resends everything). All packets are azalea's, checked
against the 26.3 jar with javap and read back by hand in `hud/wire_tests.rs`.

- Boss bars (`boss.rs`): diff of `state.environment.boss_bars` into BossEvent add / name / progress / style / remove,
  UUID = fixed high half + Bedrock entity id. Colour: Bedrock's rebecca purple is Java purple; overlays map 1:1. Bedrock
  sends a lang key as the title of vanilla bosses (`entity.wither.name`); `chat::name_or_key` turns that into a Java
  translatable. Darken/music/fog flags are always off (acacia keeps none).
- Titles (`title.rs`): the raw `SetTitle` packet (acacia's `BotEvent::Title` drops the durations): title, subtitle,
  action bar (plain and JSON rawtext variants), `SetDurations` -> titles animation, clear, reset (clear + reset times).
- Scoreboard (`board.rs`): only objectives some slot shows (sidebar, list, below name) are sent: Remove + Add, scores,
  then the slot. Fake players are owner `b<scoreboard id>` with the Bedrock name as the display component; player and
  entity entries use the player-list name (else `#<unique id>`). Java's sidebar only sorts descending, so an ascending
  objective (`setdisplay sidebar <o> ascending`) that only the sidebar shows sends each score negated, with a per-score
  `Fixed` number format that draws the real value in red (`SetScore`'s optional number format, read off the jar: a bool,
  the format type VarInt, the component). The objective's own format stays `NumberFormat::Blank`: azalea's
  `SetObjective` writes it without vanilla's presence byte, so Blank's kind 0 reads as "absent" (default red numbers).
  An ascending objective also shown in the list or below-name slot stays descending (the negated numbers would show
  there). Bedrock has no number formats of its own, so nothing else uses them.
- Ascending sidebar on the real client (`tools/qa-shots.sh board`, `tools/qa-board.sh`, 2026-11-08, shots read, the sidebar
  zoomed): Alice 9, Dan 3, Cat 12, Bob 3, Eve 7 show Cat 12, Alice 9, Eve 7, Bob 3, Dan 3 as descending and, after
  `setdisplay sidebar pts ascending`, the reverse with the real, positive, red numbers; a score change re-sorts. Ties
  follow Java's owner order, i.e. the `b<scoreboard id>` string compared case-insensitively, so creation order, not
  the alphabet (two runs, Bob created first: Bob above Dan; Dan created first: Dan above Bob, in both directions). A
  digit-count change would compare `b10` before `b9` (not shot). What Bedrock shows for ties is not known: no Bedrock
  client exists here, and the two Bedrock-side sorters in this tree disagree (acacia's `Objective::sorted` by display name,
  cinnabar's `compare_scores` by scoreboard id). Ascending meaning lowest score first is acacia's reading of `SetDisplayObjective`'s
  sort order 0, also unchecked on a Bedrock client.
- Nothing to translate: Bedrock has no tab list header/footer packet and no teams.
- Verified on the real client (`tools/qa-shots.sh hud`): sidebar with title and score, score change and reset, title +
  subtitle + action bar with colours, clear, wither boss bar (named, purple, partial) and its removal.
- Across a `Respawn` (dimension switch, death): the client keeps boss bars (`Hud`, reset only on disconnect) and the
  scoreboard (`ClientPacketListener`), so `HudSync` is carried to the next `LevelSync` (`adopt_hud`) and nothing is
  resent. The old reset-and-resend left a bar the client still showed in the Nether (Bedrock hides it there) with no
  Remove ever sent. Real client (`tools/qa-shots.sh hudswitch`): sidebar kept through Nether, back and death; the bar
  is gone in the Nether and back once, after respawn too.
- Titles that arrive while a dimension switch is pending are held (`held_titles` in `java/play.rs`) and follow the new
  level's `Respawn`; probe `hud` prints `title DuringSwitch` after the `respawn:` line, the real client shows it
  (`hudsw-2b-title.png`). Text packets from BDS carry fade times of -1; ones with a positive stay (script titles) send a
  `SetTitlesAnimation` first when the times differ from the last sent (`TitleSync`, unit-tested, no live source seen).
- Tab list score column (list slot) and below-name (`hudslots`): both draw on the real client ("3 Kill Count" under the
  name, yellow scores beside the ping bars), changes included. BDS sends no scores when a slot is set to `belowname`,
  only the ones that change afterwards (probe `slots`), same on a Bedrock client; scores set before show once changed.
- Open: custom number formats; Bedrock's own tie order for equal scores (see the riding edge pass: no source decides it).

## Mappings

- Blocks and biomes: acacia-anvil's `mapping` (Bedrock runtime id → Java state) and its light engine; chunk
  packets need sky and block light.
- Connection states (fences, walls, panes, stairs, redstone) collapse in Bedrock; recompute them from neighbours
  as acacia-anvil's fixups do, on the chunk and on each block update.
- Items: `tools/gen-items.py` inverts GeyserMC/mappings `items.json` (anvil's pinned commit) into
  `data/items.tsv`; a shared Bedrock item maps to the Java item of the same name. Geyser's `bedrock_data` is
  partly legacy, so a metadata miss falls back to the name.
- Entities: likewise from GeyserMC/mappings when needed.
- Sounds and particles (`effects/`): `tools/gen-effects.py` inverts Geyser's `sounds.json` and `particles.json`
  into `data/effects.tsv`; `data/effects_hand.tsv` loads after it and wins (aliases, sound-only level events,
  one-particle level events, world sounds). Block sounds are not tabled: `data/block_sounds.tsv` maps a block
  name to a Java sound group and the sound is `block.<group>.<event>`.
  Bedrock `LevelSoundEvent` ids are lowercase event names (`hurt`, `explode`), keyed normalised (no underscores).
  Block breaks go out as Java level event 2001 (particles and sound); its data is the Java state of the same-named
  block. A potion splash (`ParticleSplash` with a colour) is Java's level event 2002.
- `LevelEventGeneric` ids are zigzag on the wire but read as plain varints by acacia (9801 shows 19602); `generic.rs`
  decodes them. The data is named NBT tags; the position is found by name (`originX`, `posX`, a `pos` list) and the
  particle comes from the `lgeneric` hand rows. BDS sends explosions (`originX..` plus `pos<n>x..` for each block
  destroyed) and sleeping counts this way; neither needs a translation (the explosion also arrives as a plain level
  event). The vault and smash-attack rows were not seen from BDS.
- Block-state particles (`AddParticleTerrain`, `ParticlePunchBlock*`, `ParticleDestroyBlockNoSound`) become Java
  `block` particles with the state; BDS broadcasts them only for other players' digging, so they are unit-tested
  for the event table only.
- Entity sounds: a `LevelSoundEvent` with an entity unique id that the bridge has sent goes out as `SoundEntity`
  (id via `LevelSync::entities()`), else at the position. Table lookup is (event, type), then (event, any type).
  `mute` rows drop events Java has no sound for (spawn, Geyser's wrong zombie `attack`).
- Hurt sounds: BDS sends none; the Bedrock client plays them on the `EntityEvent` hurt animation, so the bridge
  does the same (Java's hurt animation packet is silent; the death event 3 plays its own sound).
- Volume and pitch: `PlaySound` carries them; `LevelSoundEvent` does not, except `note` (data is
  `instrument << 8 | note`, Java pitch `2^((note - 12) / 12)`). Everything else is volume 1 (steps 0.15), baby mobs 1.5.
- Unmapped events are dropped and counted; `RUST_LOG=effects=debug` prints the counts when the connection ends,
  `effects=trace` every sound, level event and generic event received.
- Probe: `PROBE_ARGS=fx|fxmore|fxblocks`; with `RUST_LOG=effects=trace` the bridge log lists what BDS sent.
- Oracle test: diff our tables against ViaBedrock's data and list disagreements; never ship its files.

## Items and workstations

- `items/components.rs`: Bedrock stack NBT → Java components on every stack sent: custom name, lore, Damage (only
  for items Java gives durability, below max), Enchantments (Bedrock id → Java registry id via `data/config.bin`;
  enchanted books use StoredEnchantments + glint), DyedColor. Java → Bedrock needs none: clicks are acacia moves.
- Workstations (`inventory/station.rs`, `recipes.rs`): anvil, enchanting table, smithing table, grindstone,
  stonecutter, loom, cartography table. Java slot order = inputs, result, 27 inventory, 9 hotbar. The result slot is
  computed by acacia (`station_result`, `stonecutter_choices`, `loom_result`); clicking it runs `take_*`. Shift-click
  from the inventory fills the right input (`Fill`). Anvil: `RenameItem` text + cost property; enchanting:
  `ContainerButtonClick` → `take_enchant`, option costs and clues as properties; stonecutter and loom: button =
  index into acacia's choice list. `UpdateRecipes` (stonecutter list, smithing slot sets) is sent on open.
- Probe: `PROBE_ARGS=items|anvil|rename|enchant|grind|smith|stonecut|loom|cartography|hurt`. Verified on BDS: items, anvil
  repair, enchant option, grindstone, smithing upgrade, stonecutter, cartography copy slot.
- Verified: loom (`give @s banner 1 15`; Bedrock's banner is one item with the colour as data), anvil rename
  (`PROBE_ARGS=rename`: result named, cost 1, taken), enchanting with bookshelves (`PROBE_ARGS=enchant`: costs 7/15/30
  and clues arrive once an item is in; 0/65535 before is correct), number key on a result (`Move::ResultTo`, into an
  empty hotbar slot only).
- Banner stacks carry `BannerPatterns` (`items/components.rs`, layers from `chunks/banner::layers`: Java registry
  id + 1 as a holder, dye id 15 - Bedrock colour; layout checked with javap on `ByteBufCodecs$33`), so the loom
  result shows its patterns. An ominous banner is `Type: 1` with no layers: `banner::OMINOUS` supplies them.
- Held data (seen on BDS 1.26, `tools/qa-shots.sh comps compsuse`, `tools/qa-comps.sh`): a loaded crossbow has
  `chargedItem`, a shulker box item `Items`, both in save form (`items/nested.rs`). A bundle's contents are a separate
  `InventoryContent` for the dynamic container `bundle_id` (acacia keeps them); its `storage_item_component_content`
  NBT shows up only on pickup. A lodestone compass has `trackingHandle`, answered by `PositionTrackingDBRequest`
  (`inventory/held_data.rs`). Mob buckets carry the mob's save data (`items/variants.rs`). `can_place_on` /
  `can_destroy` sit beside the NBT, not in it. The comps BDS (`tools/bds-comps.sh`) runs `tools/comps-pack` to make a
  filled bundle, which no command can.
- Not converted: decorated pot sherds, `RepairCost`, `jukebox_playable`, head profiles.
- Enchanting seed (property 3) is a 16-bit hash of the option words Bedrock sends, so the galactic text is stable per
  option set (Bedrock sends no seed).
- Result slots (`clicks::result_move`): pickup, shift, number keys and the offhand key take the result; the drop key
  takes one craft and drops it (ctrl: repeats up to 64); drags, double-click and middle-click on it do nothing.
- Brewing stand (`inventory/brewing.rs`): Java slots bottles 0-2, ingredient 3, fuel 4 over Bedrock container slots
  1-3, 0, 4; shift-clicks route potions to a bottle, blaze powder to fuel. Properties: brew time (Bedrock counts 400
  down like Java, measured) and fuel (20 after one blaze powder). Verified on BDS and on the real client (awkward
  potion turns night vision, arrow and bubbles animate). Setting a stand up with `replaceitem` leaves BDS refusing to
  open it; fill it by shift-clicks (`PROBE_ARGS=brew` shows the failure, `brewshift` works).
- Potions (`items/potions.rs`): Bedrock's potion type (the item's metadata) -> Java `potion_contents` for potion,
  splash and lingering; types without a Java potion (decay, 2) stay plain. Tipped arrows are not done.
- Trading (`inventory/merchant.rs`): `UpdateTrade` must be in the bot's packet subscription (`bedrock.rs`); the
  `TradeBook` re-parses it for the item NBT the bot's own offer list drops (enchanted-book results). Offers up to the
  trader's level go out as `MerchantOffers` (price = `buyCountA`, demand and multiplier 0; level = tier + 1, xp from
  the entity's `TradeExperience`); `SelectTrade` moves the price into the trade slots and shows the result;
  clicking the result takes one trade onto the cursor (`inventory/trade_take.rs`: acacia's `trade_once` puts the goods
  in the inventory, so they are picked up from where they landed; the cursor must be empty or hold the same plain
  item); shift repeats `trade_once` up to 64 into the inventory. The title key is mapped to Java's. Closing a trade
  or beacon screen puts the slots back (`take_back_ui`). A price carrying a potion or enchantments goes out with the
  matching exact-component predicate (`trade_cost.rs`; BDS's wandering trader has a potion payment). The goods'
  NBT (an enchanted book) never comes back from BDS and acacia predicts the stack without it, so
  `result_tags.rs` attaches the offer's NBT to the stacks the click created by server stack id (`Stacks`).
- Beacon (`inventory/beacon.rs`): levels from the pyramid, payment of one item, `SetBeacon` -> `Bot::take_beacon`
  (Java effect id -> Bedrock via the six powers). The active powers (properties 1 and 2) come from the beacon's
  block entity (`primary`, `secondary`), else from what the client last confirmed at that position. BDS did not
  update the block entity after a confirm (primary stayed 0 in the 2026-11-05 probe), so the remembered pick is what
  shows a power chosen on reopening within one session; a beacon set before the bridge started shows through the
  block entity only if the chunk carried it (not run).
- Probe: `PROBE_ARGS=brew|brewshift|trade|librarian|beacon` (`scripts/stations.rs`; `Step::Trade`, `Step::Beacon`,
  `Step::UseStand`); real client: `tools/qa-shots.sh brewing trade beacon` (`tools/qa-stations.sh`, by name only).
- Books (`items/books.rs`, `inventory/book.rs`): Bedrock `pages`/`title`/`author` as `writable_book_content` and
  `written_book_content`. Java's edit-book packet (layout checked with javap) opens the held book (`open_held_book`;
  BDS ignores page edits of an unopened book), replaces every page, deletes extras and signs on a title (acacia's
  author is "Author Unknown"; titles clip at 16, pages at 256 characters).
- Tipped arrows (`items/potions.rs`): Bedrock `arrow` with aux = potion type + 1 (6 night vision; BDS gave names
  for 6, 7, 15, 21) maps to Java `tipped_arrow` + `potion_contents`. Real client: "Arrow of Night Vision (01:00)".
- Armor trims (`items/trims.rs`): Bedrock `Trim {Material, Pattern}` as Java's `trim` (two holders, id + 1), and the
  trim a smithing result would carry. Seen on BDS 1.26 (2026-11-10, acacia `examples/trim_probe.rs`): one
  `smithing_trim` recipe `minecraft:smithing_armor_trim` with tag ingredients `trim_templates`, `trimmable_armors`,
  `trim_materials`, and a smithed chestplate worn by a second player carries `Trim {Material: "copper", Pattern:
  "sentry"}` (bare names, no namespace), so the key names here are right. acacia lacked those three tags, hence the
  empty result slot; added in acacia b35abb5 (`state/recipes/tags.rs`). Real client: `trim.result` PASS, the result
  slot and the preview doll show the copper trim.
- Suspicious stew (`items/stew.rs`): Bedrock keeps the flower in the aux value; Java wants `suspicious_stew_effects`.
  Eaten on BDS 1.26 for aux 0-20 (acacia `examples/stew_probe.rs`): 0 night vision 5 s, 1 jump boost 5 s, 2 weakness 7 s,
  3 blindness 7 s, 4 poison 11 s, 7 fire resistance 3 s, 8 regeneration 7 s, 9 wither 7 s, 10 night vision 5 s,
  11 blindness 7 s, 12 nausea 7 s; 5, 6 and 13-20 gave no effect (saturation did not rise beyond the stew's own 6 +
  7.2 with 5 and 6, so they are not saturation either). Durations are BDS's, a second shorter than Java's. The
  probe (`PROBE_ARGS=arrows`) shows the component on the stew in the window; the real client decoded it (log clean).
  Real client (`tools/qa-shots.sh stew`, shots read 2026-11-10): the survival inventory tooltip is the name only (with
  F3+H also `minecraft:suspicious_stew`, "17 component(s)"); the creative screen's hotbar tooltip adds "Food & Drinks"
  but no effect line either. Java's `SuspiciousStewEffects` tooltip needs the creative flag, which the creative screen
  sets only for the tab grid's own stacks, so no tooltip of a server-sent stew shows effects: not a bridge gap. The
  creative client's own copy proves the component arrived: it re-sent the stew's `suspicious_stew_effects` (night
  vision 100 ticks, blindness 140) in its hotbar `SetCreativeModeSlot`.
- Creative screen: opening it sends a `SetCreativeModeSlot` per hotbar slot and azalea cannot decode one whose item has
  components (values are length-prefixed), which ended the session with a silent disconnect (the error only goes to the
  bridge's stdout `error` event). `java/serverbound.rs::prepare` now skips id 57; the bridge has no creative item
  source, so nothing is lost. Real client: `stew` opens the creative screen and stays connected.
- Shift-click out of a result (`PROBE_ARGS=shiftanvil|shiftrename|shiftgrind|shiftsmith|shiftstonecut|shiftloom|
  shiftcarto|shiftcraft|shiftfurnace`, 2026-11-05 against BDS): anvil (repair, rename of a 5-stack), grindstone,
  smithing, cartography take one craft into the inventory with the inputs used up; the crafting grid crafts as often
  as the cells allow (4 crafts = 16 sticks); the furnace output stack moves whole; the stonecutter makes one stack of
  results (64 cobblestone: 32 cuts, 64 slabs, 32 cobblestone left, where Java's own shift-click would go on). The
  loom's take always landed on the cursor (acacia has no `all`), so `clicks.rs` moves it to the first empty slot. Only
  the Bedrock *server* was probed: what the Bedrock *client* sends for the stonecutter beyond one stack is unseen.
- Creative: the game mode only went out in Login and Respawn, so Java's screens treated a creative player as
  survival (the anvil's cost in red: seen, `AnvilMenu.mayPickup` reads `hasInfiniteMaterials`). `vitals.rs` now sends
  a ChangeGameMode event plus a PlayerAbilities packet (vanilla sends both; `instabuild` only comes from the
  latter) on a change (`PROBE_ARGS=gamemode`; the real client's hearts and hunger vanish in creative). The anvil's
  cost property is no longer clamped at 40. Not seen: the anvil's cost turning green on the real client (the
  `anvilcreative` check's camera aim is random, so the screen often does not open; the pass there is only the caret).
- Probe: `PROBE_ARGS=book|trim|arrows|offhand|librariancursor|beaconagain` (`scripts/gear.rs`); real client:
  `tools/qa-shots.sh tradebook anvilcreative book trim arrows stew beaconagain` (`tools/qa-gear.sh`).
- Open: other potion-like items (not done); the stonecutter's shift-click beyond one stack; a wandering trader walks off before the probe's `Interact` unless it
  comes at once; the trade result onto a cursor holding the same item is code only (not run).

## Player status

`status/` (mob effects, attributes, spawn), `maps/` and `entities/pickup.rs`. Each packet layout was read off the 26.3 jar
(javap, `docs/PROTOCOL_AUDIT.md`). `status::Tracker` outlives Java levels (it keeps what only raw Bedrock packets say:
world spawn, absorption); `StatusSync` and `MapSync` live in `LevelSync`, so a `Respawn` (new level, empty attributes,
effects and map data) resends everything.

- Effects (`status/effects.rs`): acacia's `player.effects` diffed into `UpdateMobEffect` / `RemoveMobEffect`, so the HUD
  icons, names, levels and countdown match (`effect speed 120 2` shows "Speed III 01:37"). Bedrock effect id → Java effect
  by name (`BEDROCK` table; fatal poison shows as poison; Bedrock has no glowing, luck, unluck, dolphin's grace). Flags: ambient
  1, visible (Bedrock's `particles`) 2, show icon 4. Particles around the player are not part of the effect packet: Java reads
  the `LivingEntity` entity data `effect_particles` (10, a list of `entity_effect` ARGB colours) and `effect_ambience` (11), so
  the colours of the visible effects are sent as `SetEntityData` for the player. Colours come from `MobEffects` in the jar
  (`tools/gen-status.py` writes `data/effect_colors.tsv`). A refresh to identical values leaves acacia's `Effect` equal,
  so `status/marks.rs` counts the raw `MobEffect` packets per entity and effect and a new count resends the effect
  (the Java countdown restarts; probe `effects` prints a second `effect + Speed on 1`, unit-tested).
- Effects of other players and entities (`status/entity_effects.rs`): the same diff per Java entity the level sent
  (`EntitySync::tracked`), `UpdateMobEffect` plus the particle colours as entity data. Invisibility needs no effect:
  BDS sends none for it to others, the invisible flag (`entities/metadata.rs`) carries it. Real client (`fxothers`): speed
  particles around the walker, then the walker gone (invisible, name tag too), then back; probe `effects`: cow speed and
  jump boost arrive as `effect + ... on <cow>`.
- Attributes (`status/attributes.rs`): `max_health` (hearts, base = Bedrock's max) and `movement_speed` (field of view). The
  client applies effect modifiers only server side (`LivingEntity.onEffectAdded` skips them on a client), and an
  `UpdateAttributes` removes every modifier it does not list, so the bridge sends base 0.1 plus one `bedrock_speed`
  multiplier that makes the client's total equal Bedrock's finished speed, and re-lists vanilla's `sprinting` modifier while
  the Java client sprints (its own toggle adds it, and would otherwise double). Absorption is `Player` entity data 17.
  Verified in the probe: speed effect III gives modifier 0.8, health boost 2 gives max health 32, absorption 1 gives 8.0.
  Bedrock's `movement` includes the sprint bonus (0.1 → 0.13, about 150 ms after the Java sprint flag; real-client log
  `RUST_LOG=status=debug`), so the client's total always ends on Bedrock's value. The FOV itself was not screenshotted.
- World spawn (compass): `SetSpawnPosition` (World type) → `SetDefaultSpawnPosition`, always named in the overworld because
  Bedrock's compass only points there too. BDS leaves every coordinate at i32::MIN until a spawn is set; that is skipped.
  Verified: `setworldspawn` turns the compass needle in hand.
- Pickups (`entities/pickup.rs`): `TakeItemEntity` → Java's, with the item's count; it goes out before the item's removal
  (entities leave the sent set on the next poll). Other players picking up items animate as well.
- Maps (`maps/`): acacia keeps the picture per `map_uuid` (`Trackers::maps`); for every map in the player's inventory or on
  the cursor, `MapItemData` is sent when acacia's picture changes (`Arc` identity) and after each `Respawn`. Java id =
  low 31 bits of Bedrock's; the filled map item carries the `MapId` component (`items/components.rs`). Pixels are quantised
  to Java's 61-colour, four-shade palette (`data/map_colors.tsv` from `MapColor`; nearest colour in RGB), unexplored stays
  transparent. Decorations are Bedrock's types mapped to Java's `map_decoration_type` registry ids (including villages and
  the jungle temple/swamp hut), x and y as acacia reports them (half pixels from the middle, the player pointer sits in the
  middle on the real client). The frame is hand-written: azalea's decoration enum stops at `red_x`.
- World border: Bedrock has no world border, so there is nothing to translate (`InitializeBorder` is never sent).
- Verified on the real client (`tools/qa-shots.sh status`, read the shots in `target/qa-shots`): effect HUD and the inventory
  effect panel, two heart rows plus golden absorption hearts, compass in hand turning with `setworldspawn`, a filled map in
  hand with the three placed blocks (gold, lapis, redstone) in the right quadrants and the player pointer in the middle,
  a pickup logged (`entities=debug` shows `pickup`), client log clean. Probe: `PROBE_ARGS=status|pickup`.
- Attribute modifiers beyond speed: nothing more to send. Read off the 26.3 jar: the client computes jump boost
  (`LivingEntity.getJumpBoostPower`), slow falling, haste and mining fatigue (`Player.getDestroySpeed`) from the effect
  instance it already gets; the attribute-modifier effects left (strength, weakness, haste's attack speed, jump boost's safe
  fall distance, health boost, absorption's max) only matter server side. Health boost is `max_health` (Bedrock's max).
- Map details (`maps/details.rs`): acacia's `MapImage` drops scale, locked and the decoration labels, so the raw
  `MapItemData` is read for them. The frame writes Java's scale byte (clamped 0..4), the locked flag and each marker's name
  component (banner and named markers); a change of either is a new `revision`, resent without a new picture. BDS repeats
  the packet every ~250 ms while a map is held, so only a change counts (unit test). The frame layout (type, x, y, rotation,
  optional `ComponentSerialization.OPTIONAL_STREAM_CODEC`) was read off the jar; the probe's `map_frame` now reads names.
  Not reproduced on BDS: a map used on a banner added no marker (probe `mapbanner`, `mapdeco`), so labelled decorations are
  covered by the unit test only, and a Bedrock banner marker's type and colour (`color_abgr`) are unseen.
- Recovery compass: the bridge remembers where the player died (`Tracker::track_life`) and sends it as the next
  `Login`/`Respawn`'s `last_death_location` (`java/restart.rs`). Real client (`recovery`): a held recovery compass points
  differently after a death 40 blocks east than after one 40 blocks west; probe `deathplace` prints `last death ...`.
  Java has no client representation for Bedrock's player (bed) spawn or respawn anchors (the compass shows the world spawn
  and the last death only), so those are not translated.
- Item frames (`entities/frames.rs`, `frame_sync.rs`): a Bedrock frame is a block (`frame`, `glow_frame`, state
  `facing_direction` 0..5 = down, up, north, south, west, east, the way its face points) with an `ItemFrame` /
  `GlowItemFrame` block entity: `Item` (save-format stack: `Name`, `Count`, `Damage`, `tag`, a map's `tag.map_uuid`),
  `ItemRotation` (float degrees, 45 per turn), `ItemDropChance`; an empty frame has no `Item`. Seen on BDS
  (`PROBE_ARGS=frames`, `RUST_LOG=frames=debug`). The bridge scans the bot's block entities each poll and keeps one Java
  `item_frame` / `glow_item_frame` entity per frame: spawn data = `Direction.get3DDataValue` (same numbering as
  Bedrock's), position = the block's centre (`BlockAttachedEntity.setPos` takes `BlockPos.containing`), entity data
  8 direction, 9 item, 10 rotation in eighths (javap `ItemFrame`: `DATA_ITEM`, `DATA_ROTATION` after
  `HangingEntity.DATA_DIRECTION`). The item goes through the normal conversion (`items::components::apply`), so a
  framed map carries `MapId`. An item change or a turn is a `SetEntityData`; a different facing or glow is a new entity;
  a destroyed frame (its block entity gone) is removed. A frame placed by `setblock` spawns too. The Java chunk holds air
  where the frame block is (the frame block maps to nothing). A click on the frame entity (`Interact`, main hand) becomes a
  Bedrock use of the frame block, an `Attack` a break (`blocks::frame_action`; the ack carries sequence 0).
- Maps outside the inventory (`maps/mod.rs`): `MapSync::poll` also takes the maps in frames, in other entities' hands
  and in dropped items (`EntitySync::shown_maps`), so a framed or someone else's map has its picture on the client. A
  map whose picture acacia lacks gets a Bedrock `MapInfoRequest` (no client pixels, as the viewer sends), repeated after
  5 s unanswered. On BDS the picture arrives unasked for maps made while the bridge is connected (a walker's held map, a
  walker's map put into a frame 70 blocks away); `JAVA_BRIDGE_TEST_ASK_MAPS=1` asks for every map once to exercise the
  ask (`RUST_LOG=maps=trace` prints each `map packet`, `tools/qa-mapask.py` pairs each ask with its answer).
- The ask on the real client (2026-11-08): `tools/qa-shots.sh mapask` (the hook): ask at .168, a second picture packet 4 ms
  later (26 ms after the previous one, off BDS's roughly 1 s cadence of pictures), the framed map drawn green on the client.
  `mapunasked` (no hook): `scene.sh` `PRE_BRIDGE_MAP=1` has the walker fill a map and hang it in a frame, then leave, all
  before the bridge's Bedrock player joins. BDS then sends nothing (0 map packets before the ask), the bridge asks when
  the frame spawns, BDS answers 1.54 s later (a detail-only packet, then the picture 20 ms after) and the frame shows the
  green picture. So the unasked case is a map that predates the join. A map dropped from a chest is no case:
  `replaceitem block ... map` makes the empty `map` item with no map id.
- Verified on the real client (`tools/qa-shots.sh frames framemap mapheld`, shots in `target/qa-shots`, read): a frame
  and a glow frame placed by right-click, filled by right-clicking the frame entity (diamond, sword drawn); a map the
  walker hung in the frame shows as a green picture; the walker's held map is drawn in its hand. The ascending sidebar and
  the ask path also have real-client shots now (see Scoreboard and the ask paragraph above).
- Open: the particle list uses each effect's base colour, not Java's blended potion colour; max absorption (server side
  only on Java); frame item drop chance, invisible and fixed frames (Bedrock has neither).

## Riding

`ride/` (`RideSync`, `passengers.rs`) and `entities/vehicle.rs`. acacia already tracks the seat (`Bot::vehicle`,
`SetEntityLink`), mounts and dismounts (`Bot::mount`, `dismount`) and simulates boats and horses from the player's keys
(`drive_boat`, `drive_horse`: the seated `PlayerAuthInput` carries the vehicle's own position); minecarts and pigs are moved by
the server. The bridge adds only the Java side:

- Mount: the Java right-click is the ordinary `Interact` (`combat.rs` entity click); BDS links the player and the diff below
  sends `SetPassengers`. Dismount: a shift press in `PlayerInput` while seated calls `Bot::dismount` (nested in the play loop
  like a block action); vanilla's "Press Left Shift to dismount" hint shows. The player's moves are ignored while seated
  (`MovementSync`: the client sends rotation only) and the drift check resumes on leaving, which teleports the client to acacia's
  exit spot.
- Passengers (`passengers.rs`): every tracked rider with a `riding.vehicle_of` link, plus the local player (first when it is the
  driver), grouped by vehicle and diffed against what was sent; a vehicle that is gone needs no packet (sending one logs an
  "unknown entity" warning on the client). The riding runs after the entity poll so both ends exist on the client. A rider's
  position is the client's to work out, so `EntitySync::hold_positions` drops position syncs for riders.
- Who steers: the client sends `MoveVehicle` every tick for a vehicle it controls (boat; a saddled horse, camel; a pig only with a
  carrot on a stick), nothing for minecarts. A `MoveVehicle` newer than 400 ms makes `RideSync` treat the vehicle as client-driven:
  its position syncs stop, the client's position is compared with acacia's simulated vehicle through `drift.rs` (the same rule as the
  player's own, shared) and a sustained gap is corrected with a clientbound `MoveVehicle`. Anything else is streamed as any entity.
  `PaddleBoat` is ignored (the keys come in `PlayerInput`, acacia derives its own paddles); horse jumps ride on `PlayerInput.jump`.
- Pose: a Bedrock boat's position is 0.375 above the hull bottom and its yaw 0 heads +x, Java's heads +z, so boats go out with
  `y - 0.375` and `yaw - 90` (`vehicle.rs`; before riding existed every boat was drawn turned a quarter, unseen because no check
  looked at it). Minecarts and horses need no offset (seen on the real client: cart on its rail, rider seated).
- Saddle: Bedrock's `Saddled` flag becomes Java's SADDLE equipment slot (`equipment.rs`); `AbstractHorse.getControllingPassenger`
  needs it before the client steers.
- `MoveVehicle` (serverbound) has an on-ground bool azalea lacks; it would end the session at the reader, so the byte is cut
  before decoding (`java/serverbound.rs`, docs/PROTOCOL_AUDIT.md). The chunk centre and feed order follow `ride::position` (the
  seat), since acacia's own position stays where the ride began.
- UseItem (main hand) now reaches `Bot::use_item`, and releasing the use key `release_item` (eat, throw, bow). The offhand
  attempt the client makes when the main hand passes is dropped: BDS uses nothing from the offhand (see Offhand use).
- Verified on BDS with the probe (`PROBE_ARGS=rideboat|ridecart|ridehorse|ridepig`, `tools/ride-probes.sh`; BDS: a horse needs
  `event entity @e[type=horse] minecraft:on_tame` and a saddle right-clicked on, `replaceitem ... slot.saddle` fails) and on the real
  client (`tools/qa-shots.sh ride ridecart ridehorse`: boat paddled across a pool, a minecart launched on a powered rail, a tamed,
  saddled horse ridden; each boards, moves, is seen from outside and dismounts; shots read). Boat run: no vehicle corrections;
  horse: one while galloping.
- Seat order (`passengers::Seats`): acacia keeps only who rides what, so the raw `SetEntityLink` packets are watched for the
  order of boarding and the Rider (driver) link type; `SetPassengers` lists the driver first, then boarding order (Java's first
  passenger steers). BDS made the player the driver even when a villager boarded first (the boat answered the player's keys),
  and the list followed.
- Pigs and striders: Java moves a steered one forward all the time (`getRiddenInput` is (0,0,1), javap), Bedrock only on the forward
  key. While the client drives one (`MoveVehicle` seen), `RideSync::steer` holds the forward key for acacia. Java also snaps the
  pig to the rider's yaw at once while BDS turns it slowly, so a boarding showed about three corrections in the first second.
  Two fixes (`ride/pace.rs`, `STEERED_DRIFT`): a steered pig or strider is corrected only past 3.5 blocks (not 0.6), and the
  path each side covered over a 1.2 s window gives a ratio that scales the vehicle's `movement_speed` attribute on the client
  (Java's ridden speed is linear in it), so a strider BDS runs at about 5 b/s is not left at 1.8 b/s. On the real client the pig
  took the ratio 1.11 once (`matching the vehicle speed`) after the three boarding corrections (before the wider limit).
  Proved on the real client (2026-11-08, `ridecarrot` x3 each way): boarding a pig showed 3 vehicle corrections in 3 of 3 runs
  with the limit at 0.6 and 1 in 3 of 3 with 3.5 (the one left is a 4 block gap: the Java pig turns to the rider's yaw at
  once, BDS's does not). The speed match took 1-4 windows (1.2 s each) to settle within 8 %.
  The strider ran client-driven (2 of 2 `ridestrider` runs, 0 vehicle corrections) once the scenario spawned an adult: the
  earlier "never driven" runs were a baby strider, which Java cannot saddle (`Strider.canUseSlot(SADDLE)` needs `!isBaby()`,
  so `isSaddled` is false and `getControllingPassenger` null; a client-side probe printed `saddled=false ctrl=null baby=true`
  against `saddled=true ctrl=LocalPlayer auth=true baby=false` after `ageable_grow_up`), and BDS randomly spawns a summoned
  strider as a baby or with a zombified piglin jockey that takes the first seat. The bridge was right. The speed match
  oscillates before settling: BDS's strider accelerates from 1.5 to 5-6 b/s over the first 3 s while the client's ridden
  speed is constant, so ratios of 0.71, 2.7-2.9, 1.4, 0.91, 1.1 were sent and the client ended at about 4.9 b/s against
  BDS's 5.0 (client z in the probe moved 2.5 blocks per half second). Lava untried.
- Mount health: the heart row over the hunger bar is the vehicle's health, which Java only learns from entity data index 9; sent
  for the mount types in `entities/metadata.rs` (`MOUNTS`). A camel's row went from empty containers to full. The max (the
  number of containers) comes from Bedrock's health attribute max (`ride/mounts.rs` reads the raw `UpdateAttributes`/`AddEntity`,
  acacia keeps only the current value) and goes out as a Java `UpdateAttributes` max_health for the vehicle; log line `mount max
  health` (seen for pig 10 and strider 20 on the client run). Read off the screenshots (2026-11-08): a pig shows 5 mount hearts
  in the row replacing hunger, a donkey of max health 19 and 17 showed 10 and 9 (a second row of 5 for max 30), i.e. ceil(max/2).
  A donkey, mule
  or llama gets the `CHESTED` flag as entity data 19 (saddlebags on the model; `ridedonkey` sets it with
  `event ... minecraft:on_chest` and the two chests are visible beside the rider, 2 of 2 runs); horse armour already travels as the body slot.
  The horse inventory screen (chest and armour slots as a GUI) is not bridged.
- Level restart while seated: needs no code. acacia drops the links on `ChangeDimension` and BDS dismounts on `tp`/death, so
  the new `LevelSync` starts with no seat and no `SetPassengers` goes out for the old vehicle (its entity went with the
  `Respawn`); proved by the probe (`rideboatdim`, `ridehorsedim`, `rideboatdeath`) and on the client (`ridedim`: boat, Nether
  on foot, walked, back, walked, no dismount hint). A same-dimension restart while still linked (the load-retry resend) would
  send `SetPassengers` again once both ends are re-added, since `RideSync::sent` starts empty. Scripted as `rideretry`
  (`tools/qa-rides.sh`: Nether level with the wait event skipped, minecart boarded, the 35 s watch resends). Proved on the real
  client, 3 of 3 runs with the fixed scenario (plus 1 of 2 valid runs of the first version, see below): the log shows `client
  still loading waited_s=35 retry=1 resend=true`, `passengers vehicle=<new id> riders=[1]` in the same millisecond batch as
  the resent level, `client loaded the level retries=1` 3-5 s later, the outside shot shows the player seated in the cart and
  Shift dismounts. The first "never reaches the retry" result was the scenario's `RUST_LOG=ride=debug,...`: a filter
  with no default level silences every other target, `loadwatch` included. It now starts with `info,`. The boarding step was
  also flaky (1 of 4 runs never boarded, the cart summoned too soon after the Nether `tp`), so it waits 5 s and issues the
  `ride` command twice. One more run was lost to the pooled BDS refusing the connection (infrastructure, not counted).
- Second pass (`tools/qa-rides.sh`, probes in `scripts/rides2.rs`): on the real client a pig with a carrot on a stick, a camel
  (jump bar shown, dash not measured), a donkey, a strider with a warped fungus on a stick, a boat with a villager in the second
  seat, a chest boat, a minecart over a slope and a curve, and the dimension change; on BDS and the probe also a mule, a
  llama, the boat with the villager first, and death while seated. BDS quirks: a strider is saddled by
  `event entity @e[type=strider] minecraft:on_saddled` (the right-click did nothing), a llama seats the rider after the tame
  event but has no saddle slot use and does not move (vanilla llamas cannot be ridden; the bridge only mirrors the link), a
  villager on a boat blocks the click on it (board first, then `ride ... start_riding`).
- Minecart yaw needs no turn: Java's `OldMinecartBehavior` sets yaw to atan2(dz, dx) of the travel (javap), so a cart heading +x is 0,
  heading +z 90; Bedrock reported 0 on the x rail and 270 heading south (the 180 flip does not show on the hull). Slope and curve:
  on BDS the cart climbed the ramp and took the bend (probe `ridecartslope`), on the client it ended on the course with no vehicle
  corrections (carts are streamed). Pitch: `ridecartramp` boards a cart standing on an ascending unpowered golden rail and
  shoots it from behind; in 2 of 2 runs the cart is drawn tilted about 45 degrees up toward the high end with the rider
  seated in it, so Bedrock's pitch reaches the client. Mid-run (2026-11-10, `ridecartroll`: powered rails, then a 10-block plain
  ascending slope, 14 shots after the launch; each shot costs about 0.3-0.5 s, so a 0.1 s wait is not the interval): in 1
  run the shot taken as the cart climbs shows it tilted along the rail with the rider seated in it (pitch right in motion);
  the next shot shows it level at the top and the rest level on the flat rails, a quick climb the shots cannot resolve
  (settled in the edge pass below: the tilt is the client's own). A cart at rest with a rider on a plain slope does not roll
  back on BDS, so a held-rail release does not work as a slow mover.
- `qa-shots.sh` does not build the bridge: run `cargo build --bin acacia-java-bridge` first or the run uses a stale binary
  (two runs of this pass did).
- Offhand use (checked 2026-11-10 on strict BDS 1.26, acacia `examples/offhand_probe.rs`, bridge `PROBE_ARGS=offhand`):
  the Bedrock `ItemUse` transaction does have a `hand` field, and acacia b35abb5 has `Bot::use_item_in(SlotRef::Offhand)`
  (the offhand stack as the held item, `hand` = OffHand, hotbar slot unchanged). BDS ignores it: with an empty main hand,
  3 golden apples or 3 snowballs in the offhand stay 3 after 45 ticks, while the same item in the main hand is used
  (apple 3 -> 2). Variants tried with the apple and also ignored: `hand` = MainHand with the offhand stack, an added
  `StartUsingItem` input flag, `MobEquipment` for window 119 (slot 0 and 1) before the click. No vanilla Bedrock capture
  of an offhand use exists to copy, so this is not proof that the real client cannot do it, only that no transaction
  shape we could build works. Second pass 2026-11-10 (acacia branch `misc` dc08bbc, `examples/hold_probe.rs`:
  `start_use_in` = click plus the `StartUsingItem` input flag, `release_item_in`; an observer bot reads the flags):
  bow and crossbow from the offhand are ignored (offhand and arrows unchanged, flags unchanged; the bow in the main
  hand raised the observer's using flag, so the held-use path itself works); a totem in the offhand is spent by lethal
  damage with no client action (offhand 1 -> 0, player alive), so that case needs no wiring. Shield: undecided, and
  no bridge wiring was done. Even with the shield in the MAIN hand (use plus `StartUsingItem`, held 25 ticks, with and
  without a sword in the main hand for the offhand cases) the observer saw no `BLOCKING` and no using flag, so the
  probe has no positive control for a shield. acacia's `PlayerAuthInput` flags end at 65; an unknown flag 66 got the
  probe disconnected. Discriminator to reopen: a capture of the vanilla Bedrock client raising a shield (the packets
  around it: transaction `hand`, any input flag or `PlayerAction`), then the Java offhand `UseItem` can map to it and
  Java's using-item entity flag (living flags bit 0, offhand bit 1) can show the pose. Firework while gliding with an
  offhand firework was not run: every offhand use so far (apple, snowball, bow, crossbow) is ignored at the same gate.
  A swap-use-swap would change the
  Bedrock inventory twice in view of the server and the Java window, so it is not done.
  Bridge behaviour: `UseItem(OffHand)` stays dropped (`combat.rs`); `UseItemOn(OffHand)` used to run as a second
  main-hand click and is now only acknowledged (`blocks::Action::OffhandIgnored`), `Interact(OffHand)` was already
  dropped. Probe: the Java offhand `UseItem` leaves slot 45 at 3 and the main-hand one eats (slot 36 3 -> 2).
  Discriminator to reopen: a capture of the vanilla Bedrock client using an offhand item (transaction `hand`,
  `held_item`, `hotbar_slot`, any `MobEquipment`) or a BDS build where `offhand_probe` shows the offhand count drop.
- QA scenario gotchas: BDS spawns a summoned donkey as a foal 1 time in 5, a strider as a baby or with a piglin jockey, so
  `ridedonkey` and `ridestrider` send `minecraft:ageable_grow_up` first (strider also kills the piglin); a foal is not
  saddled on Java. A `RUST_LOG` for a check needs a default level in front (`info,ride=debug`) or the other targets vanish.
- Camel dash (2026-11-10, `RIDE_LOG=info,ride=debug,acacia_java_bridge::ride=trace RIDE_LOG_LINES=30000 qa-shots.sh ridecamel`,
  1 run): walking the client and the BDS camel agree (3.8 b/s, error under 0.2). When space is held the client dashes
  (x 8.9 -> 17.5 in 0.8 s) while the BDS camel stops dead at x 9.7 and does not dash in the next 1.5 s; the bridge corrects the
  client 8 blocks back (1 vehicle correction). So the Java dash is client-predicted and BDS never mirrors it.
- Camel dash, fix (2026-11-10, branch `camel`). Java (javap `LocalPlayer.aiStep`/`sendRidingJump`): the key is sent as
  `PlayerInput.jump` while held, and on release a single `START_RIDING_JUMP` with the bar's power (0-100, `data`); there is
  no stop command, and the client dashes locally (`Camel.dashCooldown` is client-only, so the server cannot suppress it).
  Bedrock (probe `examples/camel_dash.rs`, `tools/camel-probe.sh [hold ticks]`, no bridge): BDS dashes from the ordinary
  seated jump flags (`Jumping`, `JumpDown`, `JumpCurrentRaw`, `WantUp` while held, `JumpReleasedRaw` on release) and for any
  hold, 4, 20 and 40 ticks alike (no bar timing): the camel hops and covers about 4-6 blocks more than walking in the next
  second (peak 23-31 b/s over a tick pair against 4 b/s walking). Without the jump flags it never dashes (1 probe run).
  The bridge already copies `PlayerInput.jump` to `Controls::jump`; the gap is in acacia, whose seated tick reports jump
  only for horses (`riding/horse.rs`), not for other vehicles (`riding/tick.rs` fallback: `report_keys` only). Proposal for
  acacia, not applied: in that fallback call `report_jump(input, controls.jump, was_held)` (`riding/keys.rs`) with a
  `jump_held: bool` on `Ride`, 4 lines. Proved with that change in a scratch copy of the pinned rev
  (`cargo --config <patch.toml>`, never committed; `Bot::queued_flags` is crate-private so the bridge cannot send the
  flags itself). Bridge side (`ride/dash.rs`): `START_RIDING_JUMP` while seated opens a 2.5 s window with the drift limit
  at 8 blocks, since the two dashes cover the same ground (client 17.1-18.0 blocks, BDS 17.1-17.5 over a whole run) but
  not in step. `ridecamel` in `tools/qa-rides.sh` holds space 1.5 s after walking and prints dashes, corrections and both
  travels (`camel_report`; the bridge log width is now `BRIDGE_LOG_WIDTH`, it was cut at 300 columns).
  Real client, `tools/qa-shots.sh ridecamel`, 3 runs each: bridge change with unpatched acacia (BDS does not dash): 3 of 3
  runs correct the client by 8.0-8.2 blocks; with the acacia change: 0, 0 and 1 corrections (the one 0.8 blocks, after both
  camels stopped), max gap 0.6-0.8 blocks. The outside shot shows the saddled camel with the player seated. Unproven:
  other dash cases (from rest, into a wall, up a step). Until acacia carries the change the shipped bridge only hides
  the snap for the window and then corrects the full 8 blocks (master now pins that acacia; edge cases: edge pass below).
- Strider on lava (`ridestriderlava`, 1 valid run of 4; the others lacked lava on the route because a steered strider runs
  on by itself at 5+ b/s, spawned a baby or a jockey, or the board click missed): the warm red strider stands on the lava,
  the player boards and rides, and goes purple (cold) on leaving the strip. 1 vehicle correction (6 blocks, BDS veered
  3 blocks sideways) and a speed ratio between 0.7 and 3.2 against about 1 on land, but that run's strider was a baby, so
  the lava is not isolated as the cause (resolved with an adult in the edge pass below).
- Open: two Java-side riders on one vehicle (the bridge serves one Java player), the horse inventory screen, offhand use and
  offhand interact (see above), llama carpets and caravans.
- Edge pass (2026-11-10, branch `edge`, pinned acacia camel-jump, shots read):
  - Camel dash cases (`ridecamelrest|wall|step`, `camel_variant` in `tools/qa-rides.sh`; the camel's heading after boarding
    is random, so wall and step are rings 6-8 blocks out, and a camel must be grown up first: 1 of 5 summoned camels is a
    baby that cannot be saddled, which also failed 3 wall runs before `ageable_grow_up` and 1 of 4 later ones for another
    boarding miss). From rest, 6 of 6 runs: client and BDS travel 7.1, one vehicle correction of 0.7-0.8 blocks (max gap
    0.8-1.0, final gap 0.0). Into a 3-high wall, 4 valid runs: both stop at the wall (travel 5.6-8.1, differing by under
    0.1), 0 corrections, max gap 0.1-0.2. Up a one-block step, 3 runs: both cover 17.1-18.2 blocks (the unobstructed
    dash), 0-1 corrections of 0.6-0.8, final gap 0.0-0.4. No case ends displaced, so `dash.rs` needed no change.
  - Adult strider, land to lava to land in one run (`ridestriderlava`, lava z 14-44, `tools/qa-speed.py` prints per-second
    speeds; 4 of 4 runs valid, the client drove each time, 0 vehicle corrections). On land BDS runs 5.0 b/s and the client
    settles to 4.8-5.2 (ratio 0.96-1.06) after about 3 s. On lava BDS runs 11.0-11.5 b/s and the client 11-14 (ratio
    0.98-1.27); at the lava-to-land edge the client trails for about 2 s (ratio 0.6-0.7, 3.0 against 5.0 b/s) while the
    matcher re-converges (first boarding ratios 0.72-0.77, 2.7-3.0, 1.3-1.4 as before). The strider shows purple (cold)
    on land. Fine as is: no correction fires, since the 3.5-block limit is not reached.
  - Elytra rocket attach (`tools/glide-ab.sh`, 3 pairs): attach on, corrections 0,0,0, err mean 0.7/0.7/1.9, raw mean
    5.5/4.8/7.5, raw max 9.1/7.6/9.1; off 1,0,0, 1.2/0.7/0.8, 13.7/12.8/12.2, 31.5/29.0/28.7. Kept: the client ends 2.5
    times closer to acacia's raw track and the worst gap drops from about 30 to under 10 blocks; no difference in
    corrections.
  - Minecart pitch (`ridecartroll`, 2 runs, 14 shots each, trace `cartpose`): BDS reports pitch 0.0 for the cart in all
    72 samples while it climbs. Java does not use the packet's pitch: `AbstractMinecartRenderer.oldRender` tilts the
    model by `atan(dy) * 73` from the rail's own slope (javap) and the client-side `tick` only wraps xRot, so the tilt
    comes from the rails the client has. The shots agree: tilted along the ramp while on it (also at the top rail),
    level once past the end of the rails or on flat ones. The bridge's 0 is what Java expects; the earlier "Bedrock's
    pitch reaches the client" was wrong (the renderer drew the tilt).
  - Scoreboard tie order and ascending: unobservable on this box (no Bedrock client; BDS only sends scores). Both
    Bedrock-side sorters read `SetDisplayObjective` sort order 0 as ascending, lowest first (acacia and cinnabar's
    `ScoreSortOrder::Ascending`; cinnabar breaks ties by entry id, acacia by display name then id, and cinnabar's own
    notes call its choices provisional). No evidence picks a winner, so nothing changed; Java ties stay in owner order.
  - `framemap` (5 of 5 runs pass after the fix): the walker was never blocked (`walker frame [8, -59, 7]: Ok(())`, the map
    is in the frame in the shot). The 3-of-4 flake was the bridge log line `frame changed ... FilledMap` being cut at the
    default log width before the item kind; the check now sets `BRIDGE_LOG_WIDTH=2000`.

## Milestones

1. **M0 join**: mod spawns bridge (local path), offline Bedrock to the acacia test BDS, Java client reaches play
   in a void world.
2. **M1 see**: chunks with light, player list, other players and mobs moving. Working; open: banner patterns,
   skull owners (BDS sends none: they stay on the default skin), custom-geometry skins beyond the standard-UV
   case (default skin; an animated persona face's first frame is drawn onto the head, see Skins, unverified live), elytra boost drift (see Elytra), painting sizes 4x2, 4x3 and 3x3 (not yet drawn by BDS; the anchor maths is
   unit-tested for them), wall-skull rotation of every kind but the real-client row.
   Entity metadata (`entities/metadata.rs`, `variants.rs`, `villagers.rs`): after each spawn and on change the
   bridge sends `SetEntityData` built from Bedrock metadata: flags (fire, sneak, sprint, invisible, glide), pose,
   custom name, dropped-item stacks, baby (ageable mobs, `_v2` names normalised), sheep colour/shear, cat and wolf
   variants (by recorded registry id), horse, rabbit, villager and zombie villager data. Indices are Java 26.3's
   per type chain. Bedrock numbering was read from the BDS 1.26.52 entity files (`minecraft:variant` /
   `mark_variant` component groups, see the bds-packs-in-brarchives note): wolf and cat orders match the tables;
   horse `Variant | MarkVariant << 8` matches `Horse.getVariant`/`getMarkings` (javap); villager_v2 keeps the
   profession in `Variant` (0 none ... 14 nitwit) and the biome in `MarkVariant`, `TradeTier` = level - 1.
   Equipment (`equipment.rs`): acacia's tracked `Equipment` (main/off hand, 4 armour, body) → `SetEquipment` for
   mobs and players, diffed per slot, items through `items::components::apply`. Verified live on an armor stand
   (helmet, chestplate, sword drawn). Boat wood comes from `Variant` at spawn (`kinds.rs`: 0-6 the old woods, 7
   bamboo raft, 8 cherry, 9 pale oak, read off BDS dispensers with `PROBE_ARGS=boats`; chest boats alike).
   Falling blocks send the Java state as spawn data (`falling.rs`): BDS puts the block's network hash in `Variant`
   (not the runtime id), so it goes through `BlockRegistry::runtime_id_from_hash`; verified live (sand, gravel,
   red sand give their own states).
   Armor stands (`armor_stand.rs`): client flags (always arms; small when the Bedrock scale is under 0.75) and
   the six poses from `ArmorStandPoseIndex` (13 presets, rotations from the pack's `armor_stand.animation.json`).
   BDS changes the pose index only on a sneaking, empty-handed interact (no pack event or component exists for it;
   `PROBE_ARGS=standsneak`). Verified on the real client (`tools/qa-shots.sh stands`: all 13 presets cycle and
   draw as distinct, plausible poses, e.g. crossed arms for index 5, kicked legs for the cancans; a stand
   summoned with yaw 90 faces screen-right from the south, so Bedrock's yaw sign equals Java's). The rows use Java's
   rotation convention (the first rows equal the Java NBT of the same-named poses); no per-row sign flip was found.
   Paintings (`paintings.rs`, `painting_sizes.rs`): Bedrock sends `AddPainting` (acacia's tracker ignores it) and `RemoveEntity`, so the
   raw packets are subscribed and tracked separately from the bot's entity list, then spawned as Java paintings:
   spawn data = direction (Bedrock 0 south, 1 west, 2 north, 3 east), entity data 8 direction and 9 variant from
   the title (`SkullAndRoses` -> `skull_and_roses`, unknown -> `kebab`). Java's painting variant codec is a holder
   (id + 1; `javap` on `PaintingVariant.STREAM_CODEC`), azalea writes the raw id. Bedrock's coordinates are the
   painting's true centre (0.03125 off the wall plane); Java wants an anchor block, which depends on the size
   (`Painting.calculateBoundingBox`: an even size is centred half a block towards the counter-clockwise side /
   upwards), so `painting_sizes::anchor` inverts that with the variant's size from the jar (51 variants).
   Flooring the centre was only right for odd sizes: a 1x2 hung one block too high. Verified on the real client
   with 1x2, 2x1, 2x2, 3x4 and 4x4 on 4x4 wall patches (`tools/qa-shots.sh paintings`; every painting sits inside
   its patch, 4x4 and 3x4 flush with it). Bedrock centres the painting on the clicked block like Java and takes the
   biggest that fits, so patches must be clicked off their corner to get big sizes.
   The paintings of a level are kept across a same-dimension restart (death, load retry: Bedrock announces each
   once), and `AddPainting`/`RemoveEntity` that arrive while a dimension switch is pending are held and replayed
   into the new level (before, they were dropped by the pending guard: a painting seen on returning to a dimension
   was lost). Checked with `PROBE_ARGS=paintdim` (painting, Nether and back, death: it is spawned each time).
   `/summon painting` is refused by BDS: place one from the item (`UseNorth` in the probe).
   Skins (`skins/`, `players.rs`, `mod/.../mixin/SkinDomainMixin`): investigated in the 26.3 jar. The client does
   not require a signature: `SkinManager$1.load` only logs on `SignatureState.INVALID` and keeps the textures, and
   an unsigned property is `UNSIGNED`. The one gate is `MinecraftServicesDiscoveryService.isAllowedTextureDomain`
   (Mojang hosts only), checked in `unpackTextures`. So the bridge serves each skin as a PNG from a loopback HTTP
   endpoint (`http://127.0.0.1:<port>/acacia-skin/<hash>.png`, one per session) and puts an unsigned `textures`
   property in the player-info entry; the mod's mixin allows exactly that URL shape. acacia's `PlayerSkin`
   (`state.skins`) already exposes `texture`, `cape`, `face`, `slim`, `resource_patch` and `geometry_data`; the
   persona flag and pieces are not exposed (not needed: Bedrock sends a baked `skin_data` for personas).
   - Images (`skins/image.rs`): skins are 64x64 or 64x32 as is, a 64-multiple square up to 512 box-filtered to
     64x64; capes 64x32 as is, a 64-multiple of it up to 512 wide box-filtered to 64x32 (Bedrock and Java share the
     cape UV layout). An all-transparent image (unbaked persona) or any other size is refused.
   - Model (`skins/geometry.rs`): the resource patch's default geometry decides. `geometry.humanoid.custom` is
     classic, `...customSlim` or the acacia `slim` flag is slim (`metadata.model = slim`). Any other name (persona
     geometries are `geometry.persona_<hex>_<n>`) is looked up in `geometry_data` (1.8 and 1.12+ layouts) and
     flattened when head, body and the four limbs keep the stock box UVs (arm width 3 = slim, 4 = classic);
     otherwise it is `Custom`: no SKIN entry, so the client shows the default skin for the UUID (the texture would
     map wrongly onto the Java body). A cape is still sent for such a player. Nothing at all to send = no property.
   - Secure skins (`PlayerInfoSkinMixin`, `BridgeSkins`): in 26.3 `PlayerInfo.createSkinLookup` asks
     `SkinManager.createLookup(profile, requireSecure = !isLocalPlayer)`, and a secure lookup drops every skin that
     is not Mojang-signed. So an unsigned property only ever worked for the client's own entry; every other player
     stayed on a default skin (the earlier "verified live" was a Java default skin that looked non-Steve). The
     mixin redirects that call and passes `requireSecure = false` for profiles whose `textures` are unsigned and all
     on the bridge endpoint pattern; other servers' profiles keep the signature rule.
   - Cape: a second loopback PNG and a `CAPE` entry in the same unsigned `textures` property (the mixin pattern
     covers it, same URL shape). The Java client draws it because the bridge sets every skin-part bit (`0x7f`).
   The PNG is written without compression (`skins/png.rs`). Entry hash is content-based, so the client's disk cache
   stays valid across sessions; the property hash for re-sending is the hash of the property value.
   Security: the server binds `127.0.0.1:0` only and serves nothing but exact names in its in-memory store (no
   filesystem, `..` is just a 404); requests have a 5 s deadline and a 1 KB read. What a hostile Bedrock server
   controls is bounded: image sides over 512 and non-matching sizes are refused before any scan (no multi-MB
   allocation; acacia rejects data that does not match its declared size), geometry JSON over 256 KB is not
   parsed, and the store keeps the newest 256 PNGs (a server cycling skins cannot grow memory). The player name in
   the property is the already truncated tab-list name. Residual: any local process can fetch the registered PNGs
   (they are the skins other players already show), and file names are 64-bit hashes of the pixels (a crafted
   collision would only affect skins drawn on this session). There are no PNG decoders in the bridge, so "bad PNG"
   inputs never reach one: Bedrock sends raw RGBA, and the PNGs are written by `skins/png.rs`; the Java client
   decodes them (a bad file there is its own `NativeImage` error, not ours).
   Verified live with the real client: `tools/qa-shots.sh skins` puts the walker (`WALKER_CAPE=1`, the flat tan and
   teal classic skin with a solid red cape) behind the player's view and checks red pixels; the shot shows the flat
   skin and the red cape. Not verified live: slim arms, persona/custom geometry fallback and HD downscaling (unit
   tests only; no Bedrock bot with such a skin; acacia's `Skin` has no way to send arbitrary geometry here).
   Debug aid: `RUST_LOG=acacia_java_bridge::skins=debug` logs each hosted skin and each request.
   The exemption is pinned (Security): only while connected to the bridge, only the skin server's own port, and only for
   a profile with exactly one unsigned `textures` property.
   Chunk data (`chunks/`): a changed column is diffed against what the client
   holds (`diff.rs`) and sent as block update / section blocks update; neighbours get fixup edits as block updates
   and a `light_update` for the sections whose light hash changed; a full column goes out only when new, or when
   biomes or over 1024 blocks changed. The client serves only columns inside its storage range, `max(2, radius) + 3`
   around the chunk centre (javap of 26.3: `ClientChunkCache.calculateStorageRange`, `Storage.inRange` on `chunkRadius`;
   the login packet's `chunk_radius` is the radius, no `SetChunkCacheRadius` is sent; `updateViewCenter` only moves the
   centre and a far teleport's columns overwrite the ring slots), so the worker drops them too and the feed re-marks the in-range ones dirty
   (`chunks/mod.rs` `storage_range`, unit-tested, `in_range`, `ChunkFeed::sent`); before 2026-11-08 a teleport 200 blocks away and back left the
   client with sky and no ground (the columns came back as `full=0` diffs against data the client no longer held; seen 3
   runs of `protocol`/`palette`, gone in the next, `protocol.ground` now checks it). QA flakes (2026-11-10): `client-shot.sh`
   used the fixed display `:97`, so two sessions' client runs shared and killed each other's Xvfb (no shots, `Cannot open
   display`); it now takes a free one (`Xvfb -displayfd`). `trade.offers` failed because the librarian wandered off the
   crosshair (`librarian()` now pins it with slowness 255). `trim.result` passed on world noise: the smithing result slot
   is empty (blocked in acacia, see Armor trims), so the check diffs slot boxes (`trim.inputs` PASS, `trim.result` XFAIL).
   On a machine at load 60-80 a client run can also end in `Connection Lost: Timed out` (30 s without a packet): not a
   bridge fault, re-run when quiet. Palettes on the real client
   (`tools/qa-shots.sh palette`): one chunk of 258 block-state entries (global palette) and one of 44 (6-bit linear)
   built with `setblock`, sent again after the far teleport, drawn (shots read) with the client log clean; the bridge
   logs each palette over 16 entries (`RUST_LOG=chunks=debug`, `large palette`). Heightmaps (all four kinds) come from the column (`heightmap.rs`). Block
   entities: signs and hanging signs (text, colour, glow, wax; `sign_kind` picks `Sign` or `HangingSign` from the
   Java block name; hanging signs verified with `PROBE_ARGS=hanging`) and banner patterns are Java block entity
   data (chunk and `block_entity_data`; `watch.rs` re-converts a column when one changes); beds, banner base
   colour, flower pots, shulker facing, lecterns and chests only change block states (acacia-anvil). Skulls:
   acacia-anvil maps the block to one skull and sets the rotation; `chunks/skull.rs` swaps it for the Java block
   of the block entity's `SkullType` (floor or wall, properties kept). Verified for all seven kinds: placed from items
   in the probe (`PROBE_ARGS=skulls`: skeleton and wither skeleton skulls arrive as `SkeletonSkull` and
   `WitherSkeletonSkull`, floor), and as a wall row on the real client (`tools/qa-shots.sh skulls`).
   `JAVA_BRIDGE_RESEND_3X3=1` restores the old resend. Probe: `PROBE_ARGS=edit|bes tools/smoke.sh` prints
   `TRAFFIC` per step.
3. **M2 play**: movement via key state and correction, chat and commands, break and place, hotbar. First
   playable milestone. Working: movement, knockback, chat and command output, break, place and use, the
   inventory (clicks, drags, shift, number keys, drops; hotbar selection both ways), chests, barrels, hoppers,
   dispensers, droppers and furnaces (`inventory/layout.rs`), health, hunger, XP, death and respawn. Open:
   combat (`combat.rs`: attack, interact and swing become acacia entity clicks; hurt animation, death event, mob
   health and other players' swings come back; verified with `PROBE_ARGS=fight`); riding: see Riding. Open: attack cooldown
   (the client keeps its own, the server's damage is Bedrock's) and sweep (Bedrock sends no sweep particle; Java draws it from
   the server), crit only where `Animate` reports it, offhand use. Hurt animation
   carries Java's hit direction (`hurt_dir`: Bedrock names no attacker, so the clicked mob's attacker is the player,
   else the nearest entity within 8 blocks); non-lethal mob hurt verified with `PROBE_ARGS=hurt`.
   Chat keys (`chat/keys.rs`): only key names and parameter order, never Mojang's lang. `death.*`,
   `multiplayer.player.*`, `chat.type.*` and a few command keys pass through as Java translatables (with a readable
   fallback), a hand table remaps and reorders others (`commands.give.success`), `%entity.x.name` style arguments
   become Java entity/item/block keys, our own wording covers messages Java never shows (`PHRASES`: give
   recipient, teleport victim), and everything else becomes readable text from the last key segments plus
   arguments. BDS sends the target's notice (and tellraw) as JSON: acacia keeps it in `ChatMessage::rawtext`, and
   `chat/rawtext.rs` translates only its `translate` parts; plain text is never treated as a key, so a chat line
   that looks like one stays as is. Bedrock-only `§` colour letters are mapped to Java ones. Extend the tables as
   keys turn up in `RUST_LOG=chat=debug` (every Bedrock chat and command output line) and the probe's `chat:` lines
   (`PROBE_ARGS=chat`; `tools/qa-shots.sh chat` checks the real client's log).
   Secure chat: Login says `enforces_secure_chat: true`. The toast "Chat messages can't be verified" comes from
   `ClientPacketListener.handleLogin`: it is added when the client has a `ServerData` (quick play and the server list
   both do), has not toasted yet, and `enforcesSecureChat()` is false, which is `!(Services.canValidateProfileKeys() &&
   login.enforcesSecureChat)`. `canValidateProfileKeys` is only "the services key set has profile keys": Mojang's public
   keys, fetched without an account, so an offline-account client on a networked box still passes. Proven on the real
   client (`tools/qa-shots.sh toast`, 40 shots per run): with `true` no shot shows the toast, with the hook
   `JAVA_BRIDGE_TEST_INSECURE_CHAT=1` (Login false) the toast is visible for about 5 shots (7 s). The shots start at
   the client's "Connecting to" log line (`AFTER_JOIN=1 JOIN_LOG=... JOIN_SETTLE=0`), not a timer from launch: the
   client's start-up time varies by tens of seconds under load and the old timer missed the toast. Not tested: a client that
   cannot fetch the key set (no network): by the code the toast then shows whatever Login says and nothing we send
   can suppress it (status values are not involved: the check is on Login only). It is not a chat packet problem, we
   send no player chat.
   Signed chat from a client with profile keys (`tools/qa-shots.sh signedchat`, 2026-11-08): vanilla's `handleLogin` only
   calls `prepareKeyPair` when Login's `online_mode` is true, and the bridge sends false, so a stock client (account or
   not) never sends a `ChatSessionUpdate` or a signature to the bridge today. The check flips both ends: the bridge's
   `JAVA_BRIDGE_TEST_ONLINE_MODE=1` and the mod's env hook `ACACIA_TEST_FAKE_PROFILE_KEY=1` (`FakeProfileKeyMixin`,
   `TestProfileKeys`: a locally made RSA pair with a junk Mojang signature stands in for the real keys). Then the real
   client sent a `ChatSessionUpdate` (dropped, logged), and a chat line with `signed=true` (reduced to its text, relayed by BDS and
   echoed back to the client, `<Bridge> signedhello`). `ChatCommandSigned` became reachable with the command tree below:
   the typed `/say signedcmd` arrives as `serverbound signed command arguments=1` (`tools/qa-shots.sh commands`) and BDS
   echoes it. Not proven: a real Mojang key pair (the key signature is never checked here, and cannot be without
   Mojang's public keys), and a client without a profile key (it should send the signed frame with zero signatures; not run).
   Command tree (`commands/`, 2026-11-10): BDS's `AvailableCommands` becomes `ClientboundCommands` (layout from javap of
   26.3; parser ids from `reports/registries.json`). Roots are the commands, aliases redirect; enums are literals plus a
   fallback word (Bedrock matches case-insensitively), so completion works and nothing valid is rejected; one-value enums
   are subcommands; int/float/string, target = entity, position = vec3, message = `minecraft:message` (the only parser the
   client signs), JSON/command/chained subcommands greedy, other types a word (greedy when last). Overloads merge into one
   trie and later parameters are shared across an enum's values, so the tree accepts a superset of Bedrock's syntax; it only
   advises, since the client sends any typed command. Gotchas: BDS sends `AvailableCommands` once at join, before the Java
   client exists, so `bedrock::keep_alive` keeps the packet and `play` sends it first; the `value_type` numbers of the live
   BDS differ from acacia's codegen table (message 68 not 55, string 56, positions 64/65, JSON 74, command 90; read off the
   live packet, they move with the BDS version, see the constants in `commands/mod.rs`; acacia's table should be refreshed,
   which also affects acacia-viewer's own command tree). Java's selector parser flags Bedrock-only options (`@a[r=5]`) red.
   Syntax errors: `commands.generic.syntax` (parameters: command so far with slash, bad word, rest) reads
   "Incorrect argument for command: /gamemode >>notamode<<". Proven on the real client (3 runs of the check, the last 8/8
   verdicts; shots read by hand): enum suggestions, Tab completion, typed command runs, signed `/say`, syntax message.
   Probe: `PROBE_ARGS=cmds tools/smoke.sh` prints `command tree: ...`, sends a hand-built `ChatCommandSigned` and bad commands.
   The first screenshot after `/` lags the keys by a frame, so the check judges the popup on the next shot.
   Items and workstations: see Items below.
4. **M3 accounts and shipping**: account screen with device code, binary download with SHA-256, release CI.
   Built: accounts screen and join picker, `BridgeInstaller` (hashes baked into the jar by
   `.github/workflows/release.yml` on a `v*` tag), `ci.yml`. Open: a first tagged release; downloads need the
   repo public (private release assets need auth).
5. Later: inventory and containers, combat, health and hunger, forms (mod screen over the plugin channel),
   sounds and particles, dimensions, client physics patch (mixins) to cut rubber-banding.

## Testing

- `tools/smoke.sh`: builds only the bridge and the probe (plus the walker with `SCENE=1`; `TIMES=1` prints
  per-phase seconds; dev profile keeps line tables only, no debuginfo for dependencies), leases a BDS from acacia's `tools/bds-pool.sh`, runs the bridge and
  `crates/acacia-java-probe/src/java_probe` (headless Java client, `target/debug/java_probe`) and prints the packets it got.
- `tools/client-shot.sh <png>`: the real modded client under Xvfb, quick-playing into the bridge, screenshotted.
  `mod/run/options.txt` must have the first-launch screens off (`onboardAccessibility:false`).
- `SCENE=1` on either: mobs from `tools/scene.txt` via the BDS console, plus `examples/bedrock_walker` as a
  second player (see `tools/scene.sh`). Both always set peaceful (slimes knock the player around) and give dirt.
- `tools/ui-shot.sh <wait> <steps>`: the client's menus without a server (`click=x,y`, `shot=png` steps). The
  854x480 window sits at (213,120) in the 1280x720 display at GUI scale 2: pixel = (213 + 2x, 120 + 2y).
- `PROBE_ARGS=walk|dig|die|blast|inv|chest|dim|end|endexit|fight|fx|form` scripts the probe (walk + `/say`; break + place;
  `/kill` + respawn; TNT knockback; inventory clicks; open a chest, shift-click, close; to the Nether and back,
  printing the light masks of the columns that arrive; hit a summoned chicken; sounds and particles, printing
  each Sound, LevelParticles and LevelEvent; answer forms). `CONSOLE_AFTER=<s> CONSOLE=<cmd>` on
  `PRE_CONSOLE=<cmd>` on `smoke.sh` runs a BDS command before the client joins (join while in the Nether or End);
  the probe prints the level each Login/Respawn names and each SetTime's clocks; `endexit` falls through an end portal.
  `client-shot.sh` runs one BDS console command after the client joined (e.g. `execute in nether run tp Bridge 30 70 30`).
  It prints `UNDECODED #id` for any frame azalea can't read: a broken hand-written packet. `KEYS="w=3 look=0,500 mouse1=1.5"`
  on `client-shot.sh` drives the real client through XTEST (`tools/xkeys.py`); `RUST_LOG=…movement=trace`
  logs client vs simulated positions per poll.
- Status probes: `PROBE_ARGS=status|pickup` (effects, attributes, world spawn, pickup; `map_frame` in `report.rs` reads
  `MapItemData` by hand).
- Frame and map probes (`scripts/frames.rs`): `PROBE_ARGS=frames|framemap` (frames placed, filled, turned, a glow frame, a
  floor frame; a map framed and the frame broken), and with `SCENE=1` and the walker's `WALKER_MAP=1|x,y,z` (it waits for the
  map the console gives it, which BDS hands out already filled, and keeps it or hangs it in the frame at x,y,z;
  `WALKER_STAY=1`): `framemapother`,
  `framemapheld`, `framemapfar`. `PROBE_ARGS=sidesort` is the ascending sidebar. Real client: `tools/qa-shots.sh frames
  framemap mapheld` (`tools/qa-frames.sh`). `client-shot.sh` now wraps its final ffmpeg grab in `timeout 30`: a wedged grab
  held the shared heavy lock for hours on 2026-11-07.
- Entity probes: `PROBE_ARGS=boats|stand|standsneak|painting|fall|skulls|hanging` (`scripts/ents.rs`; `paintsizes|paintdim` in `scripts/paintings.rs`; dispensers, summons,
  placed items), `chips` with `SCENE=1 WALKER_DIG=1,-61,0` (a second player breaks a block: block-chip particles and
  level event 2001 arrive with the grass state, verified). `endexit` falls through an end portal from y 140 (portal
  filled while falling): respawn into the overworld verified, no undecodable frame. `RUST_LOG=entities=debug`
  logs each spawn with the Bedrock variant. In a probe the player's reach is short: `tp` next to what it uses.
- `tools/qa-shots.sh [world forms dim containers fight ents sounds]`: the repeatable real-client pass. One client run per
  check, one `PASS|FAIL <check> <detail> <png>` line per metric (pixel diffs from `tools/qa-img.py`, BDS-side
  `FORMTEST` answers, a clean client log: no ERROR/Exception, no `Duplicate entity`), shots in `target/qa-shots`.
  PASS means the metrics held; read the pngs. `AFTER_JOIN=1` on `client-shot.sh` starts `KEYS` once the world renders
  (not on a timer); `xkeys.py` steps: `cmd=<BDS console command, + for space>`, `rclick`, `drag`, `mouse4/5` (wheel).
  `BDS_GREP=<regex>` prints matching BDS log lines, `BRIDGE_LOG_LINES=n` more bridge stderr (with `RUST_LOG=debug`).
- HUD and status probes: `PROBE_ARGS=hud|slots|titletimes|effects|mapbanner|deathplace` (`scripts/hud.rs`, `status.rs`; the probe
  prints `boss`, `objective`, `score`, `display slot`, `title ...`, `effect +/- ... on <id>` and the `respawn:` line with the last
  death location). `tools/qa-extra.sh` also has `hudswitch`, `hudslots`, `fxothers`, `mapdeco` and `recovery`.
- QA metrics must not depend on the world: `book.type` counts near-black pixels in the page's text box (`qa-img.py dark`),
  not a whole-window diff (fails at night); `open_block` aims with BDS `tp ... facing` (a target 1.1 below the floor looks
  26 degrees down at the block), not relative mouse moves from an unknown view. `mapdeco` tests the white player marker
  BDS puts on a held map (bridge log `map frame sent`, target maps): BDS added no marker for a banner. `client-shot.sh`
  `JOIN_LOG`/`JOIN_SETTLE` change what `AFTER_JOIN` waits for.
- `tools/qa-extra.sh` (sourced by qa-shots, run by name): `stands`, `skulls`, `paintings`, `loadretry`, `toast`, `hud`, `status`, `ride`,
  `ridecart`, `ridehorse` (a right-click only mounts within the client's 3-block entity range, and the crosshair must be on
  the hitbox: a `look=0,<px>` down from the `tp ... facing` view; a click that misses sends `UseItem` instead of `Interact`). Gotchas for
  writing scenes: a BDS `tp ... facing` works out the pitch from the feet, so aim at feet height (y -60) for a level view,
  and it only reaches the client when the position changes; `xkeys.py` `down=Shift_L` holds sneak across steps (the stand
  cycle); test hooks are env vars on the bridge (`JAVA_BRIDGE_TEST_SKIP_WAIT`, `JAVA_BRIDGE_TEST_INSECURE_CHAT`).
- Sounds have no audio device here (OpenAL fails to open, so the client never warns about an unknown id):
  `tools/qa-sounds.py` checks the Java names in the data tables against acacia-java-proto's sound table, and its order
  against the client's registration order (ids go out as registry numbers).
- Client facts: window 854x480 at (213,120) in the 1280x720 display, GUI scale 2; mouse sensitivity 100 px = 15 degrees.
  The harness starts the BDS commands from the keys, not a timer; BDS drops console lines written back to back
  (`cmd=` sleeps 0.4 s).
- Flaky checks under load (2026-11-08): fixed waits became conditions in `tools/xkeys.py`: `open=<s>` (right-click, wait for
  the grey container panel, click again up to twice), `waitgrey`, `waitbright`, `snap` + `waitdiff=<s>,<fraction>` (the
  window changed since the snapshot), `cmdv=<regex>@@<command>[@@<check>]` (a console line sent again until BDS's log
  answers; a slow BDS drops lines). Rates: `tools/qa-rate.sh <runs> <tag> <check...>` runs each check singly;
  `STRESS_CPUS=0-2` pins the whole pipeline to 3 cores, which reproduced the failures that machine load (load average 55-70
  on 16 cores) did not: unpinned, containers, ents and ridedonkey passed 5/5 each on the old scripts. Pinned, old scripts:
  `containers.1-chest` and `2-crafting` 3/5 (a chest or crafting table the click beat; panel=0.0 shots show the world, no
  screen), `beacon.panel` 5/5 after one miss in a first single run. Pinned, new scripts: containers 5/5 (every verdict),
  beacon 5/5, tradebook 5/5 (1/2 before `cmdv`: the villager summon line was dropped, the click then moved the camera),
  beaconagain 2/2, ents 2/2, ridedonkey 2/2 (those three never failed here, so no rate change shows). Not fixed:
  `trade.offers` pinned failed 2 of 5 (a villager BDS reported with `testfor` but absent on the client, 3 open timeouts),
  then passed 6/6 and 2/2 in other batches; cause unknown. `ridedonkey.moved`, `ents.render` and `beaconagain.shown`
  were not seen failing at all in this session, so their new waits are untested against a failure.
- Movement drift: `flock -o /tmp/jb-heavy.lock tools/phys-measure.sh [scenario ...]` (walk sprint jump sprintjump
  sneak sneakedge swim ladder stairs ice) runs one real-client session; `say` markers bracket each scenario and
  `tools/phys-report.py` prints corrections and position error from the `movement` trace. Count must not grow.
  Baseline 2026-11-05 (corrections, before -> after the vertical weight): sprintjump 4 -> 0, sneak 1 -> 0,
  (`vines`, `scaffold`, `glide` added 2026-11-05; the glide scenario selects hotbar slot 2, the rockets)
  swim 6 -> 5 at the pool edge (edge water flows and drifts acacia sideways; the harness now swims in the
  centre: 0 corrections, no before run), ladder 2 -> 1 (acacia climbs faster than Java
  predicts, so a long climb still drifts), walk, sprint, jump, sneakedge, stairs, ice 0 -> 0.
