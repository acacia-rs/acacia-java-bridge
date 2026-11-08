# Security review: skin-signature exemption, loopback endpoints, installer

Scope: `mod/` (PlayerInfoSkinMixin, SkinDomainMixin, BridgeSkins, BridgeInstaller, BridgeProcess, BridgeSession,
forms/*) and `crates/acacia-java-bridge` (skins/*, java/login.rs, forms.rs, chat/*, players.rs, args.rs).
Reviewed at master `edfc762`. Read-only analysis plus the small fixes listed under "Fixed on this branch".
Line numbers are for that commit (Java under `mod/src/main/java/dev/acacia/bridge/`, Rust under
`crates/acacia-java-bridge/src/`).

Threat model: the user runs the Java client with this mod and connects to (a) the local bridge, which talks to an
untrusted Bedrock server, and (b) possibly ordinary, possibly hostile, Java servers. Other local users and web
pages in the user's browser are also considered.

## Summary

| # | Severity | Finding | Status |
|---|----------|---------|--------|
| 1 | High | Forms channel and button-image fetch are open to any server and any URL (SSRF, memory DoS, IP leak) | fixed: remote images dropped, receiver gated to the bridge session |
| 2 | Medium | Skin exemption is global and not pinned to the bridge's port: any Java server can make the client GET any `127.0.0.1:<port>/acacia-skin/<hex>.png` | fixed: pinned to the bridge's skin port, bridge session only |
| 3 | Medium | Java listener has no authentication; any local process or user can take the Bedrock session | fixed: per-run token in a login query, first valid login wins |
| 4 | Medium | One stray connection or malformed handshake ended the whole bridge (web-page-triggerable) | fixed |
| 5 | Low | Form image path from the Bedrock server crashes the client render (`Identifier` exception) | fixed (bridge and mod) |
| 6 | Low | Bedrock player name with astral characters gets the Java client disconnected | fixed |
| 7 | Low | Skin server did not check `Host` (DNS rebinding hardening) | fixed |
| 8 | Low | Token files written with default permissions | fixed in the mod (directory `rwx------`); files inside not 0600 upstream |
| 9 | Low | Installer: fail-open to a dev path when `bridge.sha256` is missing; no download size or time cap | fixed |
| 10 | Low | Only the first `textures` property is inspected by `isBridgeProfile` | fixed |
| 11 | Info | Skin hash is a 64-bit non-cryptographic hash; store eviction vs. property cache mismatch | open |
| 12 | Info | Things checked and found sound | n/a |

## Answers to the questions asked

**What must a hostile Java server send to skip the signature check, and what does it gain?** A `PlayerInfoUpdate`
(add player) whose profile has one `textures` property with no signature, whose base64 value decodes to
`{"textures":{"SKIN":{"url":"http://127.0.0.1:<any port>/acacia-skin/<16 lowercase hex>.png"}}}`. The mixin
(`PlayerInfoSkinMixin.java:24-26`) then drops `requireSecure`, and `SkinDomainMixin.java:16-20` lets the URL through
the texture-domain check. It gains a blind, credential-less HTTP GET from the client to a loopback port of its
choosing, with a fixed path shape (finding 2). It does not gain arbitrary hosts, other paths, file reads or any
response data: the URL regex (`BridgeSkins.java:14`) is anchored, `matches()` is used, the host is the literal
`127.0.0.1`, and the path is fixed. It cannot make an unsigned skin load from a remote host.

**Can the client be made to read local files or leak info through skins?** No local file read. The only
exfiltration is the existence/timing of a local service, which the server cannot observe (it never sees the
response). The far stronger primitive is the forms channel (finding 1).

**Is the loopback skin server reachable by others?** Yes by any local user or process (loopback has no per-user
isolation), as for any localhost service. It serves only PNGs the bridge registered, by exact map lookup (no
filesystem access, `skins/server.rs:45-47`; the traversal test at `server.rs:119` passes). Names are SipHash of
the pixels, so a rebinding page cannot guess a name and cannot read cross-origin anyway (no CORS headers). Host
checking was added as hardening (finding 7). Content served is only other players' skins: low sensitivity.

**Bridge listen address and auth.** The mod passes `--listen 127.0.0.1:0` (`BridgeSession.java:44`), the default is
the same (`args.rs:26`), the skin server binds `127.0.0.1:0` (`skins/mod.rs:44`): loopback only, random ephemeral
ports. The Java side is offline mode (`online_mode: false`, `java/play.rs:264`; `login.rs` sends `LoginFinished`
with no encryption or token). Nothing authenticates the client, see finding 3.

## Findings

### 1. High: forms channel and image fetch accept any server, any URL

Evidence:
- `forms/FormPayload.java:27-30`: `registerGlobalReceiver` for `acacia_bridge:form` on every connection, not only
  the bridge's. A hostile Java server can open a `FormScreen` (a fully spoofable UI with inputs; replies go back to
  that server) and drive image loads.
- `forms/FormImages.java:55-57,69-86`: any string starting `http://` or `https://` is fetched with
  `HttpClient` (`followRedirects(NORMAL)`, line 40), from either source: a Bedrock server's form button image
  (`forms.rs` `"image": button.image`, passed through from the Bedrock packet) or a Java server's raw payload.
- `FormImages.java:72-77`: `BodyHandlers.ofByteArray()` buffers the whole body before the 2 MiB check, so a
  server streaming gigabytes exhausts the heap. The 8 s timeout bounds time, not bytes.
- `FormImages.java:96-103,114`: `ImageIO.read` (JPEG/GIF) and `NativeImage.read` with no dimension limit: a 2 MiB
  file can declare a 30000x30000 image and allocate gigabytes of native memory (decompression bomb) or an
  oversized GPU texture. Textures are registered with an ever-increasing counter and never released (lines
  108-113), and `CACHE` (line 36) is unbounded: a server rotating image URLs leaks memory.

Exploit: a Bedrock server (or Java server) sends a form whose button image is
`http://127.0.0.1:8080/admin/shutdown`, `http://169.254.169.254/latest/meta-data/` or `http://192.168.1.1/...`; the
user's machine performs the GET (SSRF to localhost and LAN, redirects followed, including http-to-http chains).
The response is not returned to the attacker but GET endpoints with side effects (dev servers, routers, local
admin APIs, `docker`/`ollama`-style local daemons) are reachable, and the image URL logs the user's real IP to the
server's own web server even through a proxy or a Bedrock relay. A crafted image gives an out-of-memory crash.

Fix (preferred order):
1. Register the form receiver only while a bridge session owns the connection (flag set in
   `BridgeSession.onListening`, cleared on disconnect), and ignore payloads otherwise.
2. Do the fetch in the bridge, not in the mod: the bridge resolves the host, refuses loopback, link-local, private
   and unique-local addresses (checking the resolved IP at connect time to defeat DNS rebinding), refuses
   redirects to such hosts, streams with a hard byte cap, validates PNG/JPEG dimensions (<= 512), re-encodes
   to PNG, and serves it from the existing skin endpoint. The mod then fetches only the loopback skin URL.
3. If it must stay in the mod: `HttpResponse.BodyHandlers.ofInputStream` with a capped read, an IP check on the
   resolved address, `Redirect.NEVER`, a dimension check before `NativeImage` allocation, a bounded LRU cache, and
   `TextureManager.release` on eviction.

### 2. Medium: skin exemption is global and not pinned to the bridge's skin port

Evidence: `BridgeSkins.java:14` accepts `127.0.0.1:\d{1,5}`; `PlayerInfoSkinMixin.java:25` and
`SkinDomainMixin.java:18` apply on every connection. The mod never learns the skin server's port: the `listening`
event carries only the Java port (`events.rs:5-7`).

Exploit: any Java server sends the profile described above with a port of its choice. The client's texture
downloader issues `GET /acacia-skin/<hex>.png` to that local port. Impact is limited by the fixed path and
credential-less GET, so Medium, but it also removes the vanilla guarantee that skins come from Mojang hosts, and it
combines with finding 1's lesson that the mod must not trust the connection's origin. If the local service happens
to answer a PNG, the image is drawn as that player's skin and cached on disk.

Fix: add `skin_port` to the `listening` event (or a new `skins` event), store it in a static set by
`BridgeSession` while the bridge connection is live (and cleared on every disconnect), and make `isBridgeUrl`
require `port == bridgeSkinPort` and `isBridgeProfile` return false when no bridge session is active. This keeps
the exemption for Bedrock players and removes it for ordinary Java servers.

### 3. Medium: the Java listener is unauthenticated

Evidence: `java/login.rs:67-86` accepts the first client that completes handshake plus `Hello`; the profile is the
client's own claim. The port is announced on stdout only (`BridgeProcess.java:91-95`) but is an ordinary TCP
port on loopback, discoverable by a local port scan.

Exploit: on a shared machine, another local user (or malware without the user's token files) connects first, or
after the legitimate client, and gets a full controllable session as the user's signed-in Xbox/Bedrock identity:
chat, commands, inventory clicks, form answers. A race against the mod's own `ConnectScreen` is easy because the
port is known to the attacker only after scanning, but the bridge keeps accepting nobody else, so the first
connector wins. Web pages in a browser cannot speak the Minecraft handshake usefully, so the browser vector is
limited to the DoS fixed in finding 4.

Fix: a per-run random token. The mod generates 128 bits, passes it via an environment variable (not argv; argv is
visible in `ps`), and the bridge requires it in a login plugin exchange (`ClientboundCustomQuery`
answered by a mod handler through `ClientLoginNetworking`) before `LoginFinished`. Cheaper interim: bridge accepts
exactly one login, then closes the listener (the real client connects within milliseconds of `listening`).
On Linux the bridge can also compare the peer's uid via `SO_PEERCRED` on loopback sockets (`/proc/net/tcp` uid) and
refuse other users.

### 4. Medium: stray connection ended the bridge (fixed)

Evidence (before): `java/login.rs` used `conn.read().await?` and `login(...).await` returned errors out of
`accept`, which `java/mod.rs:26-28` propagates with `joined?`, ending the session and the process.
Any junk on the port (a port-scanning web page doing `fetch('http://127.0.0.1:PORT')`, a browser probe, a local
scanner) killed the bridge; a connection that stalled blocked the accept loop for everyone.

Fix: `login.rs` now handles each connection under a 10 s timeout and drops bad or stalled ones, keeping the listener
alive; status pings are time-boxed too. A wrong-protocol client still gets the explanatory disconnect and the
bridge keeps waiting (previously it exited).

### 5. Low: bad form image path crashes the render (fixed on the bridge side)

`forms/FormImages.java:62` passes a Bedrock-supplied path to `Identifier.withDefaultNamespace`, which throws on
uppercase or other characters outside `[a-z0-9/_.-]`; the exception comes out of `FormScreen` rendering
(`FormScreen.java:253`) every frame, i.e. a client crash by a hostile Bedrock server (also by any Java server
via finding 1's open channel). `..` segments are legal characters and must not reach the pack lookup.

Fix (done): `forms.rs` `safe_image` drops anything that is neither an http(s) URL nor a plain lowercase resource
path without `..`. Also recommended in the mod: wrap `fromResource` in `try/catch (RuntimeException)`.

### 6. Low: astral-character player names disconnect the Java client (fixed)

`players.rs` clipped names to 16 Unicode scalars, but vanilla's `PLAYER_NAME` codec counts UTF-16 units; ten
emoji are 20 units and fail decoding in the client, disconnecting it. A hostile Bedrock server only has to
list such a player. Fixed by clipping on UTF-16 units (`clip_name`).

### 7. Low: skin server did not check `Host` (fixed)

`skins/server.rs` answered any request. With DNS rebinding a page could reach the server under its own origin; the
name is an unguessable 64-bit hash and the data is low value, so practical impact is small. `host_allowed` now refuses
a `Host` that is not `127.0.0.1:<port>` or `localhost:<port>`. Remaining low-grade issues: no cap on concurrent
connections (5 s per-request timeout only, `server.rs:20`), a single `read` of 1024 bytes (a split request line
gets a 404, which is a robustness not a security matter).

### 8. Low: refresh tokens written with default permissions

`acacia-auth` `FileTokenCache::new` calls `create_dir_all` and `store` uses `fs::write` with no mode
(`acacia-auth/src/online/cache.rs:90,125` at the pinned rev). Under a common `umask 022` the files are
world-readable (`config/acacia_bridge/tokens/*.json`), exposing Xbox refresh tokens to other local users. Fix upstream:
create files `0600` and the directory `0700` (`OpenOptionsExt::mode`, `DirBuilderExt::mode`), or in the mod
create `tokensDir()` with `PosixFilePermissions` `rwx------` before launching the bridge (the mod owns the path;
`BridgeConfig.java:62-64`). Directory permissions alone protect the files.

### 9. Low: installer

What is sound: HTTPS to `github.com` only, URL built from the mod's own version string and a fixed asset name
(`BridgeInstaller.java:31,58,106-114`); SHA-256 baked into the jar by CI before the build
(`.github/workflows/release.yml:48-58`), compared on the partial file before the atomic move (`:76-81`);
mismatch deletes the file; redirects are `NORMAL` (never https to http) and a hostile redirect target cannot
substitute a binary because the hash is pinned; no archive is extracted so there is no zip-slip; asset name has no
path input. The binary is executed from a path that was hash-verified at resolve time (an existing file is
re-hashed, `:54`).

Weak points:
- Fail-open: if `bridge.sha256` is missing from the jar, `bakedHashes()` is empty and `resolve` returns
  `devPath()`, which executes `<gameDir>/../../target/debug/acacia-java-bridge` (`:43-46`,
  `BridgeConfig.java:55-57`). A mis-built release jar would run whatever sits there. Fix: take the dev path only
  when `FabricLoader.getInstance().isDevelopmentEnvironment()`, otherwise throw.
- `configuredPath()` (system property or `config/acacia_bridge.properties`) runs any binary unverified. That is a
  deliberate local override and local-trust boundary, but should be documented, and a properties file the mod
  itself rewrites (`BridgeConfig.save`) is a persistence spot for malware already running as the user (no new
  privilege).
- No size or time limit on the download (`HttpClient` has no timeout, `ofFile` writes until EOF): a stalled or
  endless response wedges the status screen or fills the disk (GitHub is trusted, so low). Add
  `connectTimeout`, `request.timeout`, and abort past a known maximum.
- The `.part` file is created with default permissions and `setExecutable(true)` is owner-only (fine). A race
  between hash check and exec within the user's own account is not a boundary.

### 10. Low: only the first `textures` property is inspected

`BridgeSkins.java:24-43` returns on the first property. If authlib/the client consults a different property (for
instance the last, or one it unpacks differently) than the first, a profile could pass the check with a first
property and be rendered with another. Current client code reads the first via the packed-textures helper, so
this is theoretical; make it robust by requiring exactly one `textures` property.

### 11. Info

- Skin file names use `DefaultHasher` (SipHash 1-3 with zero keys, `skins/image.rs:23-27`): a hostile Bedrock
  server can compute a collision between two of its own skins (2^32 work), serving the first for the second. It
  only affects its own players. Use a SHA-256 prefix if that ever matters.
- `Store` keeps 256 files (`server.rs:19`) but the property cache allows 512 players (`skins/mod.rs:31`): a server
  flooding distinct skins evicts others' PNGs while their cached properties still point at them (404, default skin).
  Cosmetic.

### 12. Checked and sound

- Chat: Bedrock text becomes `Literal` or a whitelisted translation key (`chat/keys.rs:14-48,89-107`); no raw
  component JSON, no click or hover events, `%` in fallbacks is escaped (`chat/mod.rs:89`). Format strings and
  translatable injection are not possible; `§` codes are the only styling. Spoofed `<name> text` lines are inherent
  to chat.
- Forms to the Java side: the bridge sends/receives JSON as data (serde); replies are typed by the stored form's
  shape and bounds are checked (`forms.rs:123-149`). Payload capped at 1 MiB (`forms.rs:50`). Form text goes
  through `Component.literal` in `LegacyText` (no `Component.translatable`, no click events).
- Skin path traversal: none, the server has no filesystem access; `Host`/path/method all validated.
- Skin pictures: dimensions capped at 512 before scan (`skins/image.rs:13,51-53`), output always 64x64/64x32.
- Process spawn: `ProcessBuilder` with an argument list (no shell); `--server` and the username are single argv
  values consumed as values by `args.rs:28-30`, so they cannot inject flags. Account ids are random UUIDs and are
  sanitised by `FileTokenCache::path_for`. The port arrives over the child's stdout (trusted child). No secret is
  on the command line.
- Device-code URL goes through `ConfirmLinkScreen` (`BridgeStatusScreen.java:47`), which shows the target before
  opening it.
- Bridge stdout JSON parsing is defensive for non-JSON; a missing `port` field would throw in the reader thread
  only (the bridge is trusted).

## Status of the findings left open by the first review (branch `secfix`)

Design: docs/DESIGN.md, Security. Proven = unit test and/or the real client (`tools/qa-shots.sh forms skins`).

- 1 fixed. The mod fetches nothing for forms: `FormImages` only maps Bedrock texture paths to Java resources and
  releases its textures when the form screen closes; the bridge drops `http(s)` images in `safe_image` (a bridge-side
  fetcher was not added: it needs an HTTP client and image decoders, so URL button images are now not shown, a
  feature loss). `FormPayload` ignores and does not send anything unless `BridgeLink.connected()`. Proven: `forms.rs`
  `safe_image` test; real client forms run.
- 2 fixed. The login query tells the mod the skin server port; `BridgeSkins` accepts only that port while connected, and
  exactly one unsigned `textures` property (also closes 10). Proven: real client skins run (red cape on the
  bridge's own port). Not unit tested: the Java side has no test harness, and a hostile-server run was not made.
- 3 fixed. `ACACIA_BRIDGE_TOKEN` (128 bit, env, not argv) answered in login query `acacia_bridge:auth`; constant-time
  compare; wrong or missing answers drop that connection only; the first valid login closes the listener. Proven:
  `java/login.rs` test (no answer and wrong token dropped, listener survives, right token logs in) and `java/auth.rs`.
  Not done: `SO_PEERCRED` uid check. Residual: status pings are unauthenticated. A bridge the mod spawns is answered
  from the session token, in every environment. A bridge started by hand needs `ACACIA_BRIDGE_TOKEN` in the
  client's environment, and the mod reads it only when `FabricLoader.isDevelopmentEnvironment()` (an installed client
  ignores the variable, so it never answers a foreign loopback server). Proven on the real client 2026-11-08
  (`tools/token-check.sh`, docs/DESIGN.md Security): a dev client with the variable answered a fake loopback server
  with the token, a not-dev one did not and was refused by the real bridge. The earlier text here said the dev path
  makes the mod answer on any loopback server; that is true only in a development environment.
- 8 fixed in the mod: `securedTokensDir` creates or tightens the directory to `rwx------` before each launch.
  Upstream file mode is still default (the directory protects them).
- 9 fixed: no dev-path fallback outside a Fabric development environment; download capped at 200 MiB and 10 minutes,
  15 s connect and 30 s header timeouts, partial file deleted on failure. `configuredPath()` unchanged (deliberate
  override). Java side not unit tested.
- 11 not changed (cosmetic).

## Fixed on this branch (first review)

- `java/login.rs`: per-connection timeout and non-fatal handshake/login errors (finding 4).
- `skins/server.rs`: `Host` check plus tests (finding 7).
- `forms.rs`: `safe_image` plus test (finding 5).
- `players.rs`: UTF-16 name clipping plus test (finding 6).

Not changed, and why: findings 1, 2, 9 and 10 are Java mod changes that I could not compile or run here
(they need a design decision such as the `skin_port` event); 3 needs a protocol decision; 8 lives in
the pinned `acacia-auth` dependency (or a one-line permission set in the mod).
