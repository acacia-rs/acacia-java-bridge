#!/bin/bash
# Same interface as acacia's bds-pool.sh (`run <cmd...>`) but on a BDS that shows forms: ~/work/bds-forms-jb runs
# acacia's tools/formtest-pack (action, modal, custom, then a form to close) 3 s after the first player spawns.
# Set it up once: copy any configured BDS there without worlds, put the pack in development_behavior_packs/formtest,
# worlds/forms/world_behavior_packs.json = [{"pack_id":"6f0c1d52-3a8e-4c1b-9f37-2b1f0f6e7a01","version":[1,0,0]}],
# server.properties level-name=forms, server-port=19186. Use: POOL=tools/bds-forms.sh tools/smoke.sh (PROBE_ARGS=form).
set -uo pipefail
[ "${1:-}" = run ] || { sed -n '2,6p' "$0"; exit 2; }
shift
ctl=/srv/agents/work/acacia/acacia/tools/bds-ctl.sh
export BDS_DIR=$HOME/work/bds-forms-jb BDS_PORT=19186
cp "$(dirname "$0")/formtest-pack/scripts/main.js" "$BDS_DIR/development_behavior_packs/formtest/scripts/main.js"
(cd "$BDS_DIR" && bash "$ctl" stop > /dev/null && rm -rf worlds/forms/db worlds/forms/level.dat* && bash "$ctl" start > /dev/null)
"$@"
rc=$?
(cd "$BDS_DIR" && bash "$ctl" stop > /dev/null)
grep FORMTEST "$BDS_DIR/bds.log" | cut -c1-200
exit $rc
