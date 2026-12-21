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
