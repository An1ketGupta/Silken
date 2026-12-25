#!/bin/sh
# Saves pictures of the mockup into shots/. Usage: sh shots.sh name=scene,theme,mode ...
cd "$(dirname "$0")"; here=$(pwd -W 2>/dev/null || pwd); edge="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"; n=0
for a in "$@"; do
  name=${a%%=*}; IFS=, read -r s t m <<X
${a#*=}
X
  ( d=$(mktemp -d); timeout 50 "$edge" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files --user-data-dir="$(cygpath -w "$d")" --force-device-scale-factor=1.5 --window-size=1600,900 --virtual-time-budget=4000 --screenshot="$(cygpath -w "$here/shots/$name.png")" "file:///$(echo "$here" | sed 's/ /%20/g')/index.html?scene=$s&theme=$t&mode=$m" >/dev/null 2>&1; rm -rf "$d" ) &
  n=$((n+1)); [ $((n%4)) = 0 ] && wait
done; wait
