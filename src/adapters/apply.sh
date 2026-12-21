# Run in the authenticated SSH channel. Only lease state is kept on tmpfs.
set -eu
umask 077
if [ -z "$plan" ] && [ ! -e "$dir/owner" ]; then
 echo released
 exit 0
fi
mkdir -p "$dir"
exec 9>"$dir/lock"
flock -w 12 9
fail() { echo "$1" >&2; exit 1; }
# Same cleanup is used on release, setup failure and lease expiry.
release=$(cat <<'CLEAN'
set -eu
if [ ! -f "$dir/owner" ] || [ "$(cat "$dir/owner")" != "$owner" ]; then exit 0; fi
if [ -f "$dir/ingress" ]; then
 if tc qdisc show dev "$dev" | grep -q '^qdisc ingress ffff:'; then
   tc qdisc del dev "$dev" ingress
 fi
 rm -f "$dir/ingress"
fi
if [ -f "$dir/ifbs" ]; then
 while read -r ifb; do
  if [ -e "/sys/class/net/$ifb" ]; then ip link del "$ifb"; fi
 done < "$dir/ifbs"
 rm -f "$dir/ifbs"
fi
if [ -f "$dir/root" ]; then
 if tc qdisc show dev "$dev" | grep -q '^qdisc htb 6a51:'; then tc qdisc del dev "$dev" root handle 6a51:; fi
 rm -f "$dir/root"
fi
rm -f "$dir/owner" "$dir/plan" "$dir/token"
CLEAN
)
export dev dir owner
if [ -e "$dir/owner" ] && [ "$(cat "$dir/owner")" != "$owner" ]; then fail "该接口正由另一实例管理"; fi
if [ -z "$plan" ]; then
 sh -c "$release"
 echo released
 exit 0
fi
verify() {
 [ -f "$dir/plan" ] && [ "$(cat "$dir/plan")" = "$plan" ] || return 1
 q=$(tc qdisc show dev "$dev") || return 1
 if [ "$download" = 1 ]; then
  echo "$q" | grep -q "^qdisc htb 6a51:" || return 1
  classes=$(tc class show dev "$dev")
  filters=$(tc filter show dev "$dev" parent 6a51:)
 fi
 if [ "$upload" = 1 ]; then
  echo "$q" | grep -q '^qdisc ingress ffff:' || return 1
  incoming=$(tc filter show dev "$dev" parent ffff:)
 fi
 while read -r slot mac down up; do
  if [ "$down" -gt 0 ]; then
   echo "$classes" | grep -q "class htb 6a51:$slot " || return 1
   [ "$(echo "$filters" | grep -c "flowid 6a51:$slot ")" = 2 ] || return 1
  fi
  if [ "$up" -gt 0 ]; then
   [ "$(echo "$incoming" | grep -c "device ${prefix}$slot)")" = 2 ] || return 1
   tc class show dev "${prefix}$slot" | grep -q 'class htb 6a52:1 ' || return 1
  fi
 done <<ROWS
$rows
ROWS
}
classify() {
 local iface="$1" parent="$2" minor="$3" rate="$4" burst
 burst=$((rate / 100))
 [ "$burst" -ge 2 ] || burst=2
 [ "$burst" -le 1024 ] || burst=1024
 tc class add dev "$iface" parent "$parent:" classid "$parent:$minor" htb rate "${rate}kbit" ceil "${rate}kbit" burst "${burst}k" cburst "${burst}k"
}
if ! verify; then
 sh -c "$release"
 old=$(tc qdisc show dev "$dev")
 if echo "$old" | grep -vE '^qdisc (fq_codel|pfifo_fast|noqueue|mq) 0:' | grep -q .; then fail "已有 QoS 队列，未覆盖"; fi
 echo "$owner" > "$dir/owner"
 trap 'sh -c "$release"' EXIT
 if [ "$download" = 1 ]; then
  tc qdisc add dev "$dev" root handle 6a51: htb
  touch "$dir/root"
 fi
 if [ "$upload" = 1 ]; then
  tc qdisc add dev "$dev" handle ffff: ingress
  touch "$dir/ingress"
 fi
 # Match local prefixes before per-MAC filters. Never include a WAN default route.
 pref=1
 for net in $nets; do
  case "$net" in *:*) proto=ipv6; match=ip6;; *) proto=ip; match=ip;; esac
  if [ "$download" = 1 ]; then tc filter add dev "$dev" parent 6a51: protocol "$proto" pref "$pref" u32 match "$match" src "$net" flowid 6a51:0; fi
  if [ "$upload" = 1 ]; then tc filter add dev "$dev" parent ffff: protocol "$proto" pref "$pref" u32 match "$match" dst "$net" action pass; fi
  pref=$((pref+1))
 done
 pref=1000
 while read -r slot mac down up; do
  if [ "$down" -gt 0 ]; then classify "$dev" 6a51 "$slot" "$down"; fi
  if [ "$up" -gt 0 ]; then
   ifb="${prefix}$slot"
   ip link add "$ifb" type ifb
   echo "$ifb" >> "$dir/ifbs"
   ip link set "$ifb" up
   tc qdisc add dev "$ifb" root handle 6a52: htb default 1
   classify "$ifb" 6a52 1 "$up"
  fi
  for proto in ip ipv6; do
   if [ "$down" -gt 0 ]; then tc filter add dev "$dev" parent 6a51: protocol "$proto" pref "$pref" u32 match ether dst "$mac" flowid "6a51:$slot"; fi
   if [ "$up" -gt 0 ]; then tc filter add dev "$dev" parent ffff: protocol "$proto" pref "$pref" u32 match ether src "$mac" action mirred egress redirect dev "$ifb"; fi
   pref=$((pref+1))
  done
 done <<ROWS
$rows
ROWS
 printf '%s\n' "$plan" > "$dir/plan"
 verify || fail "tc 队列或过滤器回读失败"
fi
trap 'sh -c "$release"' EXIT
echo "$token" > "$dir/token"
# A newer revision overrides older sleepers. No cron task or installed daemon.
nohup sh -c '
 sleep "$1"
 exec 8>"$dir/lock"
 flock -x 8 || exit 1
 [ "$(cat "$dir/token" 2>/dev/null)" = "$2" ] || exit 0
 exec sh -c "$3"
' gs-release "$ttl" "$token" "$release" 9>&- </dev/null >/dev/null 2>&1 &
kill -0 "$!"
trap - EXIT
echo applied
