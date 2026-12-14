#!/usr/bin/env bash
set -eu
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
mkdir -p "$dir/linux" "$dir/fsr" "$dir/game path"
cp -r linux/uma "$dir/linux/"
export LARP_LINUX_DATA="$dir/data" LARP_RESOLUTION=720p LARP_FRAME_GENERATION=4
cat > "$dir/linux/run.sh" <<'RUN'
set -eu
[[ $LARP_RESOLUTION == 1280x720 && $LARP_FRAME_GENERATION == off && $LARP_FRAME_RATE == 30 ]]
[[ $2 == -- && $3 == --console && $4 == series-s ]]
echo "$LARP_UPSCALER"
RUN
start=$dir/linux/uma/launch
"$start" --shortcut "$dir/Steam shortcut" "$dir/game path"
"$dir/Steam shortcut" | grep -qx off
if "$start" --fsr "$dir/fsr" "$dir/game path" 2>/dev/null; then exit 1; fi
echo mock > "$dir/fsr/amd_fidelityfx_loader_dx12.dll"
"$start" --fsr "$dir/fsr" --low "$dir/game path" | grep -qx fsr
ini=$dir/data/7952987A/settings.ini
cmp "$ini" linux/uma/low.ini
echo custom > "$ini"
if "$start" --low "$dir/game path" 2>/dev/null; then exit 1; fi
grep -qx custom "$ini"
if "$start" --opt bogus "$dir/game path" 2>/dev/null; then exit 1; fi
"$start" --trace --opt all "$dir/game path" | grep -Fx 'Requested UMA controls: trace,workers,schedule,prep,fence,reuse'
