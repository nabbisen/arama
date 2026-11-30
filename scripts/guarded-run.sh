#!/usr/bin/env bash
# guarded-run.sh — run one heavy local command (a build, a test suite, a
# release build) the way the local-machine resource rules require.
#
#   scripts/guarded-run.sh [--expect SECONDS] -- COMMAND [ARGS...]
#
# Before starting it waits until the 1-minute load average is at most half
# the cores (another heavy run on the machine finishes first) and until the
# CPU is below the resume temperature if it is already at the limit. It then
# runs COMMAND in its own process group at the lowest priority (niceness 19,
# set outright rather than added, so a parent at a negative niceness does not
# leave it above normal; idle I/O class), with CARGO_BUILD_JOBS and
# RUST_TEST_THREADS at half the cores. While it runs, the hottest CPU sensor
# is read every few seconds: at GUARD_MAX_C the whole group is paused
# (SIGSTOP) until the CPU is back under GUARD_RESUME_C, then resumed.
#
# A run is stopped, and reported, when it stalls: no CPU time used for
# GUARD_STALL_SECS while not paused, or longer than three times --expect.
# At the end it reports the duration, the peak temperature and the time spent
# paused, and exits with COMMAND's status (124 for a stopped run).
#
# Linux only: it reads /sys/class/hwmon. If no CPU sensor is found it says so
# and runs throttled without the heat guard.
#
# Environment (defaults): GUARD_MAX_C=85, GUARD_RESUME_C=70, GUARD_INTERVAL=3,
# GUARD_STALL_SECS=300, GUARD_JOBS=<half the cores>. GUARD_TEMP_FILE (tests only):
# a file holding one temperature, read instead of the sensors.

set -u

max_c=${GUARD_MAX_C:-85}
resume_c=${GUARD_RESUME_C:-70}
interval=${GUARD_INTERVAL:-3}
stall_secs=${GUARD_STALL_SECS:-300}
cores=$(nproc)
half=$(( cores / 2 ))
[ "$half" -ge 1 ] || half=1
jobs=${GUARD_JOBS:-$half}
expect=0

say() { printf '[guard] %s\n' "$*" >&2; }

while [ $# -gt 0 ]; do
    case "$1" in
        --expect) expect=${2:?--expect needs a number of seconds}; shift 2 ;;
        --) shift; break ;;
        *) break ;;
    esac
done
[ $# -gt 0 ] || { say "usage: $0 [--expect SECONDS] -- COMMAND [ARGS...]"; exit 2; }
[ "$resume_c" -lt "$max_c" ] || { say "GUARD_RESUME_C must be below GUARD_MAX_C"; exit 2; }

# The hottest reading of the CPU's own sensors (AMD k10temp/zenpower, Intel
# coretemp), in whole degrees C; empty when there is none.
cpu_sensor_dirs=()
for dir in /sys/class/hwmon/hwmon*; do
    case "$(cat "$dir/name" 2>/dev/null)" in
        k10temp|zenpower|coretemp) cpu_sensor_dirs+=("$dir") ;;
    esac
done
cpu_temp() {
    # Test seam: a file holding one number stands in for the sensors.
    if [ -n "${GUARD_TEMP_FILE:-}" ]; then cat "$GUARD_TEMP_FILE"; return; fi
    local hottest="" value file
    for dir in "${cpu_sensor_dirs[@]}"; do
        for file in "$dir"/temp*_input; do
            [ -r "$file" ] || continue
            value=$(( $(cat "$file") / 1000 ))
            if [ -z "$hottest" ] || [ "$value" -gt "$hottest" ]; then hottest=$value; fi
        done
    done
    printf '%s' "$hottest"
}
load_over_half() {
    awk -v half="$half" '{ exit !($1 > half) }' /proc/loadavg
}

if [ "${#cpu_sensor_dirs[@]}" -eq 0 ] && [ -z "${GUARD_TEMP_FILE:-}" ]; then
    say "no CPU temperature sensor found; running throttled, without the heat guard"
fi

# 1. One heavy run at a time on the machine.
if load_over_half; then
    say "load average $(cut -d' ' -f1 /proc/loadavg) is above $half (half of $cores cores): waiting for it to fall"
    while load_over_half; do sleep 10; done
fi

# 2. Do not start hot.
t=$(cpu_temp)
if [ -n "$t" ] && [ "$t" -ge "$max_c" ]; then
    say "CPU at ${t} C (limit $max_c): waiting until it is under $resume_c C"
    while t=$(cpu_temp); [ "$t" -ge "$resume_c" ]; do sleep "$interval"; done
fi

# 3. Run COMMAND in its own process group (job control gives the background
#    job a group whose id is its pid), throttled.
set -m
CARGO_BUILD_JOBS=$jobs RUST_TEST_THREADS=$jobs \
    bash -c 'renice -n 19 -p $$ >/dev/null 2>&1; exec ionice -c 3 "$@"' guarded-run "$@" &
pid=$!
set +m

start=$(date +%s)
peak=$(cpu_temp)
paused=0
paused_since=0
paused_total=0
stopped_reason=""
last_cpu=-1
last_cpu_change=$start

group_cpu_seconds() {
    ps -eo pgid=,times= | awk -v g="$pid" '$1 == g { s += $2 } END { print s + 0 }'
}
resume_group() { kill -CONT -- "-$pid" 2>/dev/null; }
stop_group() {
    resume_group
    kill -TERM -- "-$pid" 2>/dev/null
    sleep 5
    kill -KILL -- "-$pid" 2>/dev/null
}
trap 'say "interrupted: stopping the run"; stop_group; exit 130' INT TERM

say "started: $* (jobs/test threads: $jobs, niceness 19, idle I/O)"
while kill -0 "$pid" 2>/dev/null; do
    # Notice the end within a second; check sensors and progress each interval.
    for _ in $(seq "$interval"); do
        sleep 1
        kill -0 "$pid" 2>/dev/null || break 2
    done
    now=$(date +%s)
    t=$(cpu_temp)
    if [ -n "$t" ]; then
        if [ -z "$peak" ] || [ "$t" -gt "$peak" ]; then peak=$t; fi
        if [ "$paused" -eq 0 ] && [ "$t" -ge "$max_c" ]; then
            kill -STOP -- "-$pid" 2>/dev/null
            paused=1; paused_since=$now
            say "CPU at ${t} C: paused until under $resume_c C"
        elif [ "$paused" -eq 1 ] && [ "$t" -lt "$resume_c" ]; then
            resume_group
            paused=0; paused_total=$(( paused_total + now - paused_since ))
            say "CPU at ${t} C: resumed"
        fi
    fi
    if [ "$paused" -eq 0 ]; then
        cpu=$(group_cpu_seconds)
        if [ "$cpu" != "$last_cpu" ]; then last_cpu=$cpu; last_cpu_change=$now; fi
        if [ $(( now - last_cpu_change )) -ge "$stall_secs" ]; then
            stopped_reason="no CPU time used for ${stall_secs}s (stalled)"
        fi
    fi
    if [ "$expect" -gt 0 ] && [ $(( now - start - paused_total )) -gt $(( expect * 3 )) ]; then
        stopped_reason="running more than three times the expected ${expect}s"
    fi
    if [ -n "$stopped_reason" ]; then
        say "stopping: $stopped_reason"
        stop_group
        break
    fi
done

wait "$pid" 2>/dev/null
status=$?
[ -n "$stopped_reason" ] && status=124
end=$(date +%s)
if [ "$paused" -eq 1 ]; then paused_total=$(( paused_total + end - paused_since )); fi
say "finished: exit $status, $(( end - start ))s (paused ${paused_total}s), peak CPU ${peak:-unknown} C"
exit "$status"
