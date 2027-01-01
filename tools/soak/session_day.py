#!/usr/bin/env python3
"""A long day with many sessions on one station (docs/19 §2.7).

Usage: tools/soak/session_day.py <station binary> <new folder> [hours] [port]

The soak test has one long session. This program does what a user does in a
day: sessions one after the other, other targets and camera modes between
them, and one long pause. The station runs with the simulated camera and
microphone and with its own library in the new folder. A short run also
works, for example 0.05 hours, and shows that the program itself is correct.

Checks (the exit code is 1 when one fails):
- each simulated own shot of a session is in the session, and no other shot is,
- the stored session is equal to the live session at its end,
- the camera pipeline drops no frame, and no background task starts again,
- the memory grows by less than 50 MiB after the warm-up, and the numbers of
  threads and open files do not grow from session to session.
"""

import json
import os
import pathlib
import subprocess
import sys
import time
import urllib.error
import urllib.request

SESSIONS = 12
PAUSE_AFTER = 6  # the long pause comes after this session
PAUSE_PART = 1 / 8  # of the complete time
TARGETS = ("issf_10m_air_pistol", "issf_10m_air_rifle")
MEMORY_GROWTH_MIB = 50
SHOT_MATCH_US = 60_000
ROOT = pathlib.Path(__file__).resolve().parents[2]


class Station:
    def __init__(self, binary, folder, port, scenario):
        self.base = f"http://127.0.0.1:{port}/api/v1"
        self.log = open(folder / "station.log", "wb")
        environment = {
            **os.environ,
            "HOME": str(folder),
            "XDG_DATA_HOME": str(folder / "data"),
            "XDG_CONFIG_HOME": str(folder / "config"),
            "OOSST_HISTORY_PATH": str(folder / "oosst.db"),
            "OOSST_SETTINGS_PATH": str(folder / "settings.json"),
            "OOSST_APP_SETTINGS_PATH": str(folder / "app.json"),
            "OOSST_NO_TRAY": "1",
        }
        arguments = ["--no-open", "--no-tray", "--port", str(port), "--simulate", str(scenario)]
        self.process = subprocess.Popen(
            [binary, *arguments], env=environment, stdout=self.log, stderr=subprocess.STDOUT
        )
        for _ in range(100):
            try:
                self.get("/info")
                return
            except OSError:
                time.sleep(0.1)
        raise SystemExit(f"the station did not start: {folder / 'station.log'}")

    def call(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        headers = {"content-type": "application/json"}
        request = urllib.request.Request(self.base + path, data, headers, method=method)
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                return json.loads(answer.read() or b"null")
        except urllib.error.HTTPError as error:
            text = error.read().decode(errors="replace")[:400]
            raise RuntimeError(f"{method} {path}: {error.code} {text}") from None

    def get(self, path):
        return self.call("GET", path)

    def action(self, name, **args):
        return self.call("POST", "/session/action", {"name": name, "args": args})

    def resources(self):
        """Resident memory in MiB, threads and open files (Linux only)."""
        process = pathlib.Path(f"/proc/{self.process.pid}")
        status = dict(
            line.split(":", 1) for line in (process / "status").read_text().splitlines() if ":" in line
        )
        files = len(list((process / "fd").iterdir()))
        return int(status["VmRSS"].split()[0]) / 1024, int(status["Threads"]), files


def write_scenario(folder, seconds):
    scenario = json.loads((ROOT / "testdata/scenarios/basic_ap10.json").read_text())
    scenario["duration_s"] = int(seconds) + 600
    scenario["shots"]["count"] = int(seconds / 8) + 100
    scenario["events"] = []
    path = folder / "day.json"
    path.write_text(json.dumps(scenario))
    return path


def view(snapshot):
    keys = ("number", "t_us", "x_mm", "y_mm", "score_int", "score_tenths", "counted_tenths", "status")
    return [[shot.get(key) for key in keys] for shot in snapshot["shots"]]


def run_session(station, index, seconds, problems):
    target = TARGETS[index % len(TARGETS)]
    new = {"title": f"Session {index + 1}", "target_id": target, "input_mode": "camera"}
    station.call("POST", "/session", new)
    if station.get("/session")["status"] == "created":
        station.action("session.start")
    time.sleep(seconds)
    live = station.get("/session")
    origin = station.get("/simulator")["session_origin_us"]
    station.action("session.end")
    ended = station.get("/session")
    stored = station.get(f"/history/sessions/{ended['session_id']}")["snapshot"]
    if view(stored) != view(ended):
        problems.append(f"session {index + 1}: the stored session is not the live session")
    # The first and the last seconds are not in the check: a shot there can
    # come before the 300 ms of tracking or after the end of the session.
    first, last = 1_000_000, live["elapsed_us"] - 1_000_000
    truth = station.get(
        f"/simulator/truth?from_ms={origin // 1000}&to_ms={(origin + last) // 1000}"
    )["shots"]
    expected = [shot["t_us"] - origin for shot in truth]
    expected = [t_us for t_us in expected if first <= t_us <= last]
    shots = [shot["t_us"] for shot in live["shots"]]
    near = lambda t_us, others: any(abs(t_us - other) <= SHOT_MATCH_US for other in others)
    missed = [t_us for t_us in expected if not near(t_us, shots)]
    all_truth = [shot["t_us"] - origin for shot in truth]
    extra = [t_us for t_us in shots if first <= t_us <= last and not near(t_us, all_truth)]
    if missed:
        problems.append(f"session {index + 1}: {len(missed)} of {len(expected)} shots missed: {missed[:5]}")
    if extra:
        problems.append(f"session {index + 1}: shots that nobody fired: {extra[:5]}")
    return target, len(expected), len(missed)


def measure_scale(station, target):
    """Measures the scale of a target; an image must show the target."""
    camera = station.get("/devices/cameras")[0]["id"]
    for attempt in range(60):
        try:
            path = f"/devices/cameras/{camera}/calibration/scale"
            return station.call("POST", path, {"target_id": target})
        except RuntimeError as error:
            last = error
            time.sleep(0.5)
    raise last


def change_mode(station, index):
    """Selects the next frame rate of the simulated camera."""
    camera = station.get("/devices/cameras")[0]["id"]
    form = station.get(f"/devices/cameras/{camera}/modes")["formats"][0]
    size = form["sizes"][0]
    rate = size["frame_rates"][index % 2]  # 100 fps and 50 fps
    keys = ("interval_numerator", "interval_denominator")
    mode = {"fourcc": form["fourcc"], "width": size["width"], "height": size["height"]}
    station.call("PUT", f"/devices/cameras/{camera}/mode", mode | {key: rate[key] for key in keys})
    return rate["fps"]


def day(station, total, problems):
    pause = total * PAUSE_PART
    length = (total - pause) / SESSIONS
    started = time.monotonic()
    first = None
    for target in TARGETS:
        measure_scale(station, target)
    for index in range(SESSIONS):
        fps = change_mode(station, index // 3)
        target, fired, missed = run_session(station, index, length, problems)
        if index == PAUSE_AFTER - 1:
            time.sleep(pause)
        document = station.get("/diagnostics")
        drops = document["camera"]["performance"]["pipeline_drops_since_station_start"]
        late = station.get("/simulator")["camera"]["frames_late"]
        memory, threads, files = station.resources()
        print(
            f"{time.monotonic() - started:6.0f} s  session {index + 1:2}  {target}  {fps:g} fps  "
            f"shots {fired - missed}/{fired}  drops {drops}  camera late {late}  "
            f"memory {memory:.0f} MiB  threads {threads}  files {files}",
            flush=True,
        )
        if drops:
            problems.append(f"session {index + 1}: {drops} dropped frames")
        if document["station"]["task_restarts"]:
            problems.append(f"session {index + 1}: a background task started again")
        # The start value comes after the warm-up of the soak test (600 s)
        # and after at least two sessions, one for each target.
        if first is None and index >= 1 and time.monotonic() - started >= min(600, total / 4):
            first = (memory, threads, files)
    growth = memory - first[0]
    if growth > MEMORY_GROWTH_MIB:
        problems.append(f"the memory grew by {growth:.0f} MiB")
    if threads > first[1] + 4 or files > first[2] + 4:
        problems.append(f"threads {first[1]} to {threads}, open files {first[2]} to {files}")


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    binary, folder = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
    hours = float(sys.argv[3]) if len(sys.argv) > 3 else 8.0
    port = int(sys.argv[4]) if len(sys.argv) > 4 else 18590
    folder.mkdir(parents=True)
    total = hours * 3600
    problems = []
    station = Station(binary, folder, port, write_scenario(folder, total))
    try:
        day(station, total, problems)
    finally:
        station.process.terminate()
        code = station.process.wait(30)
    if code:
        problems.append(f"the station stopped with the code {code}")
    log = (folder / "station.log").read_text(errors="replace")
    problems += [f"log: {line[:300]}" for line in log.splitlines() if "panicked" in line or " ERROR " in line]
    print("\n".join(problems) or "all checks passed")
    raise SystemExit(1 if problems else 0)


if __name__ == "__main__":
    main()
