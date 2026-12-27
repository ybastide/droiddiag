#!/bin/sh
# Faux téléphone pour les tests : l'état est dans le dossier de ce script.
#   system, user, disabled, removed : un paquet par ligne
#   refuse : paquets que le fabricant protège ; lost : le téléphone ne répond plus
D=$(cd "$(dirname "$0")" && pwd)
touch "$D/refuse" "$D/removed" "$D/disabled" "$D/apps"
#   apps : « paquet numéro-de-version empreinte », pour les applis dont la version compte
echo "$*" >> "$D/log"
[ "$1" = start-server ] && exit 0
if [ "$1" = devices ]; then
  printf 'List of devices attached\n'; cat "$D/devices"; exit 0
fi
[ -f "$D/lost" ] && { echo "error: device 'X' not found" >&2; exit 1; }
drop() { grep -vxF "$1" "$2" > "$2.n"; mv "$2.n" "$2"; }
for last; do :; done
# le contenu d'un faux APK est le nom de son paquet
case "$3" in
  pull) [ -f "$D/no-pull" ] && exit 1
    [ -f "$D/slow-pull" ] && { printf x > "$5"; sleep 30; }
    cp "$D/apks$4" "$5"; [ -f "$D/bad-pull" ] && echo abime >> "$5"; exit 0 ;;
  push) [ -f "$D/no-push" ] && exit 1
    [ -f "$D/slow-push-short" ] && { touch "$D/slow-push-active"; sleep 1; rm -f "$D/slow-push-active"; }
    [ -f "$D/slow-push" ] && { printf x > "$D/apks$5"; sleep 30; }
    cp "$4" "$D/apks$5"; [ -f "$D/bad-push" ] && echo abime >> "$D/apks$5"; exit 0 ;;
  install|install-multiple)
    [ -f "$D/no-install" ] && { echo "adb: failed to install: Failure [INSTALL_FAILED_USER_RESTRICTED: Install canceled by user]" >&2; exit 1; }
    case "$*" in *" -r --user 0 "*) ;; *) echo "options" >&2; exit 1;; esac
    set -- $(grep -a -o 'PKG=[^ ]* CODE=[0-9]* SIG=[0-9a-f]* ' "$last" | sed 's/[A-Z]*=//g')
    if [ -n "$1" ]; then
      set -- "$@" $(sed -n "s/^$1 //p" "$D/apps")
      [ -n "$5" ] && [ "$5" != "$3" ] && { echo "adb: failed to install: Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match]" >&2; exit 1; }
      [ -n "$4" ] && [ "$4" -gt "$2" ] && { echo "adb: failed to install: Failure [INSTALL_FAILED_VERSION_DOWNGRADE]" >&2; exit 1; }
      sed "/^$1 /d" "$D/apps" > "$D/apps.n" && mv "$D/apps.n" "$D/apps" || exit 1
      echo "$1 $2 $3" >> "$D/apps"
      grep -q "^$1\( \|$\)" "$D/user" "$D/system" || echo "$1 null" >> "$D/user"
      drop "$1" "$D/removed"
    else drop "$(head -1 "$last")" "$D/removed"; fi
    echo Success; exit 0 ;;
esac
[ "$1" = -s ] && [ "$3" = shell ] || { echo "appel sans -s" >&2; exit 1; }
shift 3
case "$1 $2" in
  "getprop "*) sed -n "s/^$2=//p" "$D/props" ;;
  "date "*) sleep 1; date +%Y%m%d-%H%M%S ;;
  "settings get") sed -n "s/^$4=//p" "$D/settings" ;;
  "cmd package")
    if [ "$3" = resolve-activity ]; then printf 'priority=0 preferredOrder=0\ncom.miui.home/.launcher.Launcher\n'
    elif ! grep -qxF "$last" "$D/system"; then echo "NameNotFoundException: $last" >&2; exit 1
    else drop "$last" "$D/removed"; echo "Package $last installed for user: 0"; fi ;;
  "pm list")
    shift 3; s=0; d=0; t=0; i=0; u=0; f=
    [ "$1 $2" = "--user 0" ] || { echo "sans --user 0" >&2; exit 1; }
    shift 2
    for a; do case $a in -s) s=1;; -d) d=1;; -3) t=1;; -i) i=1;; -u) u=1;; *) f=$a;; esac; done
    [ $t = 1 ] && SYS=/dev/null || SYS="$D/system"
    [ $s = 1 ] && USR=/dev/null || USR="$D/user"
    awk -v d=$d -v i=$i -v u=$u -v f="$f" '
      FILENAME ~ /\/disabled$/ { off[$1]; next }
      FILENAME ~ /\/removed$/ { gone[$1]; next }
      (!u && $1 in gone) || (d && !($1 in off)) || (f != "" && !index($1, f)) { next }
      { print "package:" $1 (i ? "  installer=" $2 : "") }' "$D/disabled" "$D/removed" "$SYS" "$USR" ;;
  "pm path")
    for f in base $([ -f "$D/one-apk" ] || echo split_config.fr); do
      p="/data/app/~~ab==/$last-cd==/$f.apk"; mkdir -p "$D/apks${p%/*}"; { echo "$last"; echo "$f"; } > "$D/apks$p"; echo "package:$p"
    done ;;
  "mkdir -p") mkdir -p "$D/apks$3" ;;
  "rm -f") rm -f "$D/apks$3" ;;
  "am broadcast") ;;
  "dumpsys package")
    set -- $(grep "^$last " "$D/apps") && [ -n "$1" ] || { echo "Unable to find package: $last"; exit 0; }
    printf 'Activity: .ExceptionActivity\nPackages:\n  Package [%s] (1a2b):\n    versionCode=%s minSdk=21 targetSdk=34\n    versionName=%s.0\n    signatures=PackageSignatures{77 version:2, signatures:[%s], past signatures:[]}\n' "$1" "$2" "$2" "$3" ;;
  "stat -c") wc -c < "$D/apks$4" | tr -d ' ' ;;
  "sha256sum "*) sha256sum "$D/apks$2" | sed "s# .*#  $2#" ;;
  "pm disable-user")
    grep -qxF "$last" "$D/refuse" && { echo "java.lang.SecurityException: Cannot disable system packages." >&2; exit 255; }
    [ -f "$D/slow-disable" ] && { touch "$D/slow-disable-active"; sleep 1; rm -f "$D/slow-disable-active"; }
    echo "$last" >> "$D/disabled"; echo "Package $last new state: disabled-user"
    [ -f "$D/lose-after" ] && grep -qxF "$last" "$D/lose-after" && touch "$D/lost"; : ;;
  "pm enable") drop "$last" "$D/disabled"; echo "Package $last new state: enabled" ;;
  "pm uninstall") echo "$last" >> "$D/removed"; echo Success ;;
  *) echo "commande inconnue : $*" >&2; exit 1 ;;
esac
