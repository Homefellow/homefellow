#!/usr/bin/env bash
# The family screen on the Android tablet emulator, with the Riveras (invented) set up by a grown-up's phone (the
# command-line device here, as Sam) against a mailbox on this machine, and the tablet joined as the household's
# shared device with its family screen on. Takes a screenshot of each place, landscape and portrait, into
# apps/android/out/screen/. The debug app must be installed; the emulator must be the one adb sees.
#
#   apps/android/scripts/screen-shots.sh [--keep]     (--keep: leave the mailbox running and the tablet set up)
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
cmd="$here/scripts/cmd.sh"
out="$here/out/screen"
bundle=org.homefellow.app
mkdir -p "$out"
(cd "$root" && CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --quiet --release -p homefellow-mailbox -p homefellow-cli)
tmp=$(mktemp -d /tmp/hf-android-screen-XXXXXX)
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
"$root/target/release/homefellow-mailbox" "127.0.0.1:$port" "$tmp/mailbox.sqlite" >"$tmp/mailbox.log" 2>&1 &
pid=$!
cleanup() { kill $pid 2>/dev/null; "$adb" reverse --remove "tcp:$port" 2>/dev/null; rm -rf "$tmp"; }
[ "${1:-}" = --keep ] || trap cleanup EXIT INT TERM HUP
# The tablet reaches the mailbox at the same address as the phone: its loopback, carried to this machine's.
"$adb" reverse "tcp:$port" "tcp:$port" >/dev/null
mailbox="http://127.0.0.1:$port"
sam() { "$root/target/release/homefellow-cli" "$tmp/sam" "$1"; }
field() { python3 -c "import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1]))" "$1"; }
# A fresh command id each time (a subshell can't count).
uid() { od -An -N8 -tx1 /dev/urandom | tr -d ' \n'; }
day() { python3 -c "import datetime,zoneinfo,sys; print((datetime.datetime.now(zoneinfo.ZoneInfo('America/Chicago')).date()+datetime.timedelta(days=int(sys.argv[1]))).isoformat())" "$1"; }

echo "== Sam's phone sets the Riveras up"
sam "{\"do\":\"start\",\"id\":\"$(uid)\",\"mailbox\":\"$mailbox\",\"household\":\"The Riveras\",\"name\":\"Sam\",\"device_name\":\"Sam's phone\",\"time_zone\":\"America/Chicago\",\"week_starts\":\"sunday\"}" >/dev/null
SAM=$(sam '{"do":"status"}' | field 'd["person"]')
sam "{\"do\":\"change_entity\",\"id\":\"$(uid)\",\"entity\":\"$SAM\",\"change\":{\"picture\":\"person-04\",\"fields\":{\"type\":\"person\",\"role\":\"adult\",\"lives_here\":true}}}" | field 'd["ok"]' >/dev/null
person() {
    pic=""; [ -n "$2" ] && pic="\"picture\":\"$2\","
    sam "{\"do\":\"add_entity\",\"id\":\"$(uid)\",\"entity\":{\"name\":\"$1\",$pic\"fields\":{\"type\":\"person\",\"role\":\"$3\",\"lives_here\":true}}}" | field 'd["id"]'
}
JO=$(person Jo person-07 adult)
ELI=$(person Eli person-01 child)
NORA=$(person Nora "" child)
BISCUIT=$(sam "{\"do\":\"add_entity\",\"id\":\"$(uid)\",\"entity\":{\"name\":\"Biscuit\",\"picture\":\"animal-01\",\"fields\":{\"type\":\"animal\",\"kind\":\"dog\"}}}" | field 'd["id"]')
event() { # title day start end place whom...
    t=$1; d=$(day "$2"); s=$3; e=$4; p=$5; shift 5
    whom=$(printf '"%s",' "$@" | sed 's/,$//')
    if [ -n "$p" ]; then p="\"$p\""; else p=null; fi
    sam "{\"do\":\"add_event\",\"id\":\"$(uid)\",\"title\":\"$t\",\"starts\":\"${d}T$s\",\"ends\":\"${d}T$e\",\"place\":$p,\"for\":[$whom]}" | field 'd["ok"] or d' | grep -v True || true
}
event "School run" 0 07:45 08:00 "At the corner" "$ELI" "$NORA"
event "Dentist" 0 09:00 10:00 "Dr. Lee" "$ELI"
event "Lunch with Dana" 0 12:30 13:30 "Rosie's Diner" "$SAM"
event "Soccer" 0 17:00 18:00 "Riverside field" "$NORA"
event "Bake the pies" 0 18:30 19:30 "For tomorrow" "$SAM" "$JO" "$ELI" "$NORA"
event "Biscuit's grooming" 1 10:00 11:00 "Paws and Claws" "$BISCUIT"
event "Swim lesson" 1 16:30 17:15 "Jo drives" "$NORA"
event "Ava's birthday party" 2 14:00 16:00 "Bounce World" "$NORA"
event "Parent-teacher evening" 2 18:00 19:00 "" "$SAM" "$JO"
event "Video call with Grandpa" 3 16:00 16:30 "" "$SAM" "$JO" "$ELI" "$NORA"
event "Piano" 3 16:30 17:15 "" "$ELI"
event "Dinner with Gran" 4 18:30 20:30 "" "$SAM" "$JO" "$ELI" "$NORA"
# Sam's work calendar, shown as busy only: the screen says "Sam is busy" and never the title.
d0=$(day 0); d2=$(day 2); dm=$(day -7); dx=$(day 60)
at() { python3 -c "import datetime,zoneinfo,sys; print(datetime.datetime.fromisoformat(sys.argv[1]).replace(tzinfo=zoneinfo.ZoneInfo('America/Chicago')).astimezone(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.000Z'))" "$1"; }
sam "{\"do\":\"take_calendar_reading\",\"reading\":{\"calendar\":{\"key\":\"seed-work\",\"name\":\"Work\",\"colour\":\"#6E6E73\",\"account\":\"Exchange\"},\"from\":\"$dm\",\"to\":\"$dx\",\"from_at\":\"$(at ${dm}T00:00)\",\"to_at\":\"$(at ${dx}T00:00)\",\"permission\":true,\"finished\":true,\"events\":[{\"source_id\":\"W1\",\"title\":\"Quarterly review\",\"starts\":\"${d0}T14:00\",\"ends\":\"${d0}T15:30\",\"starts_at\":\"$(at ${d0}T14:00)\",\"ends_at\":\"$(at ${d0}T15:30)\",\"all_day\":false,\"time_zone\":\"America/Chicago\"},{\"source_id\":\"W2\",\"title\":\"Planning\",\"starts\":\"${d2}T09:00\",\"ends\":\"${d2}T12:00\",\"starts_at\":\"$(at ${d2}T09:00)\",\"ends_at\":\"$(at ${d2}T12:00)\",\"all_day\":false,\"time_zone\":\"America/Chicago\"}]}}" | field 'd.get("ok"), d.get("error"), d.get("message")'
sam "{\"do\":\"set_shown_as\",\"id\":\"$(uid)\",\"key\":\"seed-work\",\"shown_as\":\"busy_only\"}" | field 'd.get("ok"), d.get("error")'
todo() {
    who=""; [ -n "$2" ] && who=",\"who\":\"$2\""
    timing=""; [ -n "$3" ] && timing=",\"timing\":{\"way\":\"on\",\"due\":\"$(day $3)\"}"
    sam "{\"do\":\"add_todo\",\"id\":\"$(uid)\",\"title\":\"$1\"$who$timing}" | field 'd["ok"] or d' | grep -v True || true
}
todo "Book Biscuit's grooming" "$JO" -2
todo "Pack Eli's swim bag" "$SAM" 0
todo "Sign Nora's field trip form" "$JO" 0
todo "Take the bins out" "" 0
todo "Renew the Honda's registration" "" 2
chore() { sam "{\"do\":\"add_chore\",\"id\":\"$(uid)\",\"chore\":{\"title\":\"$1\",\"icon\":\"$2\",\"days\":127,\"stars\":$3,\"for_whom\":[$4]}}" | field 'd["id"]'; }
BED=$(chore "Make your bed" bed 1 "\"$ELI\",\"$NORA\"")
chore "Feed Biscuit" bowl 1 "\"$ELI\"" >/dev/null
chore "Empty the dishwasher" dish 2 "\"$ELI\"" >/dev/null
READ=$(chore "Read for 20 minutes" book 2 "\"$ELI\"")
chore "Set the table" table 1 "\"$NORA\"" >/dev/null
chore "Shoes by the door" shoe 1 "\"$NORA\"" >/dev/null
chore "Water the plants" plant 2 "\"$NORA\"" >/dev/null
reward() {
    child=""; [ -n "${4:-}" ] && child=",\"child\":\"$4\""
    sam "{\"do\":\"add_reward\",\"id\":\"$(uid)\",\"reward\":{\"title\":\"$1\",\"icon\":\"$2\",\"stars\":$3$child}}" | field 'd["ok"] or d' | grep -v True || true
}
reward "Movie night" film 20 "$ELI"
reward "Pancake Saturday" treat 15 "$NORA"
reward "A day at the zoo" park 60
for i in 1 2 3 4 5 6 7 8; do sam "{\"do\":\"tick_chore\",\"id\":\"$(uid)\",\"chore\":\"$READ\",\"child\":\"$ELI\",\"on\":\"$(day -$i)\"}" >/dev/null; done
for i in 1 2 3 4 5 6 7 8 9; do sam "{\"do\":\"tick_chore\",\"id\":\"$(uid)\",\"chore\":\"$BED\",\"child\":\"$NORA\",\"on\":\"$(day -$i)\"}" >/dev/null; done
for t in Bread Eggs Yogurt; do
    i=$(sam "{\"do\":\"add_list_items\",\"id\":\"$(uid)\",\"texts\":[\"$t\"]}" | field 'd["id"]')
    sam "{\"do\":\"tick_list_item\",\"id\":\"$(uid)\",\"item\":\"$i\"}" >/dev/null
done
sam "{\"do\":\"add_list_items\",\"id\":\"$(uid)\",\"texts\":[\"Cheddar\",\"Coffee\",\"Apples\",\"Dog food\",\"Whipped cream\",\"Pumpkin purée\",\"Pie crust\",\"Bananas\",\"Milk\"]}" >/dev/null
HW=$(sam "{\"do\":\"add_list\",\"id\":\"$(uid)\",\"name\":\"Hardware store\",\"icon\":\"box\"}" | field 'd["id"]')
sam "{\"do\":\"add_list_items\",\"id\":\"$(uid)\",\"list\":\"$HW\",\"texts\":[\"Picture hooks\",\"AA batteries\",\"Furnace filter\"]}" >/dev/null
GR=$(sam "{\"do\":\"add_list\",\"id\":\"$(uid)\",\"name\":\"Packing for Gran's\",\"icon\":\"bag\"}" | field 'd["id"]')
sam "{\"do\":\"add_list_items\",\"id\":\"$(uid)\",\"list\":\"$GR\",\"texts\":[\"Phone chargers\",\"Board games\",\"Toothbrushes\",\"Pajamas\"]}" >/dev/null
sam '{"do":"sync"}' | field 'len(d["sent"])' >/dev/null
INVITE=$(sam '{"do":"invite","adult":false}' | field 'd["invite"]')

echo "== the tablet joins as the household's, shared, and turns its family screen on"
"$adb" uninstall "$bundle" >/dev/null 2>&1 || true
"$adb" install "$here/app/build/outputs/apk/debug/app-debug.apk" >/dev/null
"$adb" shell am start -W -n "$bundle/.MainActivity" >/dev/null
"$cmd" "{\"do\":\"join\",\"id\":\"$(uid)\",\"invite\":\"$INVITE\",\"shared\":true,\"device_name\":\"Kitchen tablet\"}" | field 'd.get("role"), d.get("error"), d.get("message")'
TABLET=$("$cmd" '{"do":"status"}' | field 'd["device"]')
"$cmd" '{"do":"sync"}' >/dev/null
sam '{"do":"sync"}' >/dev/null
# Its layout and the grown-ups' code, set on Sam's phone, as "Whose is this? The household's, shared" does.
sam "{\"do\":\"set_device_settings\",\"id\":\"$(uid)\",\"device\":\"$TABLET\",\"change\":{\"family_screen\":true}}" | field 'd.get("ok"), d.get("error"), d.get("message")'
sam "{\"do\":\"set_screen_code\",\"id\":\"$(uid)\",\"device\":\"$TABLET\",\"code\":\"2468\"}" | field 'd.get("ok"), d.get("error"), d.get("message")'
sam '{"do":"sync"}' >/dev/null
"$cmd" '{"do":"sync"}' >/dev/null
"$adb" shell am force-stop "$bundle"
"$adb" shell am start -W -n "$bundle/.MainActivity" >/dev/null
sleep 3

# No "Viewing full screen" note over the shots.
"$adb" shell settings put secure immersive_mode_confirmations confirmed
shot() { # name extras...
    name=$1; shift
    "$adb" shell am start -n "$bundle/.MainActivity" --es at "${AT:-07:42}" "$@" >/dev/null 2>&1
    sleep 2.5
    "$adb" exec-out screencap -p > "$out/$turn-$name.png"
}
for turn in landscape portrait; do
    echo "== shots, $turn"
    "$adb" shell settings put system accelerometer_rotation 0
    "$adb" shell settings put system user_rotation "$([ $turn = landscape ] && echo 0 || echo 1)"
    sleep 3
    shot today --es place today
    shot filter --es place today --es filter "$ELI"
    shot week --es place week
    shot day --es place week --es sheet day
    shot chores --es place chores
    shot lists --es place lists
    shot who --es place today --es sheet who
    shot code --es place chores --es sheet code
    shot type --es place lists --es sheet type
    shot keepon --es place today --es sheet keepon
    shot rest --es rest resting
    shot night --es rest night
    "$adb" shell am start -n "$bundle/.MainActivity" --es rest awake --es place today >/dev/null 2>&1
done
"$adb" shell settings put system user_rotation 0
echo "shots in $out"
