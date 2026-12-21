set -eu
test -r /etc/openwrt_release || { echo '没有找到 OpenWrt 系统信息' >&2; exit 1; }
. /etc/openwrt_release
echo "version $DISTRIB_DESCRIPTION"
for tool in ip tc flock nohup awk grep; do
 command -v "$tool" >/dev/null || echo "missing $tool"
done
for mod in sch_htb sch_ingress cls_u32 act_mirred act_gact ifb; do
 if [ ! -d "/sys/module/$mod" ] && [ ! -e "/lib/modules/$(uname -r)/$mod.ko" ]; then
   echo "missing $mod"
 fi
done
test "$(id -u)" = 0 || echo "missing root"
# Only report devices, never gateways or public addresses. Keep all default
# routes for multi-WAN, including source-specific IPv6 defaults.
for family in 4 6; do
 ip -o -"$family" route show default 2>/dev/null | awk -v af="$family" '
   $1=="default" {for (i=1;i<NF;i++) if ($i=="dev" && !seen[$(i+1)]++) print "wan" af,$(i+1)}'
done
# netifd also knows the underlying link for e.g. pppoe-wan. Its shell
# library may be unavailable and must not change the probe environment.
if [ -r /lib/functions/network.sh ]; then
 (
   set +eu
   . /lib/functions/network.sh
   for family in 4 6; do
     if [ "$family" = 4 ]; then network_find_wan name || continue
     else network_find_wan6 name || continue
     fi
     network_get_device l3 "$name" || continue
     network_get_physdev l2 "$name" || l2=""
     echo "uplink$family $l3 $name $l2"
   done
 ) 2>/dev/null || true
fi
for link in /sys/class/net/*; do
 n=${link##*/}
 case "$n" in lo|ifb*|gsif*|docker*|veth*|tun*|sit*|br-*|dummy*|gre*|erspan*|teql*|ip6*) continue;; esac
 if [ -d "$link/brport" ]; then echo "iface $n"; fi
done
if [ ! -d "/sys/class/net/$dev" ]; then
 echo "missing 找不到接口-$dev"
elif [ -d "/sys/class/net/$dev/bridge" ]; then
 echo "missing 请选择实际接口而非网桥"
else
 lan="$dev"
 if [ -L "/sys/class/net/$dev/master" ]; then lan=$(basename "$(readlink -f "/sys/class/net/$dev/master")"); fi
 echo "lan $lan"
 # The neighbor table identifies the bridge, not the physical port. Match
 # learned MACs to members of this bridge only, when the firmware supports it.
 if [ -d "/sys/class/net/$lan/brif" ]; then
   if command -v brctl >/dev/null; then
     {
       for member in "/sys/class/net/$lan/brif/"*; do
         [ -r "$member/port_no" ] || continue
         number=$(cat "$member/port_no") || continue
         printf 'port %d %s\n' "$number" "${member##*/}" || continue
       done
       brctl showmacs "$lan" 2>/dev/null || true
     } | awk '$1=="port" {p[$2]=$3; next} $3=="no" && ($1 in p) {print "fdb",$2,p[$1]}'
   elif command -v bridge >/dev/null; then
     bridge fdb show br "$lan" 2>/dev/null | awk '$2=="dev" && !/permanent|self|static/ {print "fdb",$1,$3}'
   fi
 fi
 ip -o -4 route show dev "$lan" | awk '/scope link/ && $1 ~ /^[0-9].*\// {print "v4 "$1}'
 ip -o -6 route show dev "$lan" | awk '$1 ~ /:/ && $1 ~ /\// {print "v6 "$1}'
 if command -v tc >/dev/null; then
   tc qdisc show dev "$dev" | while read -r q type handle rest; do
     case "$type:$handle" in
       fq_codel:0:|pfifo_fast:0:|noqueue:0:|mq:0:) ;;
       htb:6a51:|ingress:ffff:) [ -f "$dir/owner" ] && [ "$(cat "$dir/owner")" = "$owner" ] || echo "missing 已存在队列-$type";;
       *) echo "missing 已存在队列-$type";;
     esac
   done
 fi
fi
if pidof clash >/dev/null; then echo "clash yes"; fi
if [ -r /tmp/dhcp.leases ]; then awk '{print "lease "$2" "$3" "$4}' /tmp/dhcp.leases; fi
ip neigh show | awk '/lladdr/ && !/FAILED|INCOMPLETE/ {for(i=1;i<=NF;i++) if($i=="lladdr") print "neighbor "$(i+1)" "$1" "$3" "$NF}'
echo "done"
