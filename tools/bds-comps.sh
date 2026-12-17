#!/bin/bash
# Same interface as acacia's bds-pool.sh (`run <cmd...>`) but on a BDS with tools/comps-pack: ~/work/bds-comps-jb,
# port 19188, made on first use from a copy of pool instance 0 without its world.
set -uo pipefail
[ "${1:-}" = run ] || { sed -n '2,3p' "$0"; exit 2; }
shift
R=$(cd "$(dirname "$0")" && pwd)
ctl=/srv/agents/work/acacia/acacia/tools/bds-ctl.sh
export BDS_DIR=$HOME/work/bds-comps-jb BDS_PORT=19188
exec 8> "$BDS_DIR.lock"
flock 8
if [ ! -x "$BDS_DIR/bedrock_server" ]; then
  cp -r "$HOME/work/bds-pool/0" "$BDS_DIR"
  rm -rf "$BDS_DIR"/worlds/* "$BDS_DIR"/*.log "$BDS_DIR/console"
  sed -i -E "s/^server-port=.*/server-port=$BDS_PORT/; s/^server-portv6=.*/server-portv6=$((BDS_PORT + 1))/; s/^level-name=.*/level-name=comps/; s/^level-type=.*/level-type=FLAT/" "$BDS_DIR/server.properties"
fi
pack=$BDS_DIR/development_behavior_packs/comps
mkdir -p "$pack" "$BDS_DIR/worlds/comps"
cp -r "$R/comps-pack/." "$pack/"
echo '[{"pack_id":"b7a0c8e4-2d51-4a53-9a0e-6c1d0f3e8a11","version":[1,0,0]}]' > "$BDS_DIR/worlds/comps/world_behavior_packs.json"
(cd "$BDS_DIR" && bash "$ctl" stop > /dev/null && rm -rf worlds/comps/db worlds/comps/level.dat* && bash "$ctl" start > /dev/null 8>&-)
"$@"
rc=$?
(cd "$BDS_DIR" && bash "$ctl" stop > /dev/null 8>&-)
grep COMPS "$BDS_DIR/bds.log" | cut -c1-200
exit $rc
