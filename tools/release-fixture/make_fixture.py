#!/usr/bin/env python3
"""Make the upgrade fixture of one published release (NFR-DATA-002).

    python3 tools/release-fixture/make_fixture.py 0.10.0

The script downloads the Linux x86_64 archive of the release, checks it
against `SHA256SUMS`, and starts the released station with empty folders and
the simulator. It makes user data over the REST API and changes each setting
that is safe to change. Then it reads the facts back from the released
station and writes `testdata/releases/<version>/`:

- `oosst.db.zst`: the library
- `settings.v1.json` or `settings.v2.json`: the settings file
- `station-settings.v1.json`: the camera settings, as the station gives them
- `session.oosst.zst`: the export of the first session
- `expected.json`: the facts for `tests/release_upgrade.rs`

It needs Python 3.12 or newer without more packages, and the program `zstd`
when Python is older than 3.14. It opens no camera and no
microphone: the station runs with `--simulate`. It never uses the data of the
user: each folder of the station is a new temporary folder.
"""

import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCENARIO = ROOT / "testdata/scenarios/basic_ap10.json"
RELEASES = "https://github.com/KajbaM/oosst/releases/download"
TARGET = "issf_10m_air_pistol"
API = "/api/v1"

COMPARISONS = {
    "schema": "oosst.comparisons.v1",
    "name": "Our club",
    "updated": "2026-12-28",
    "results": [
        {
            "id": "club_2026",
            "kind": "field",
            "discipline_id": "10m_air_pistol",
            "name": "club championship",
            "year": 2026,
            "shots": 40,
            "scoring": "integer",
            "scores_tenths": [3800, 3700],
            "source": "The result list of the club",
        }
    ],
}

# Settings that the script must not change, with the reason.
SKIPPED_SETTINGS = {
    "network.lan_enabled": "opens the station to the network",
    "network.mdns": "needs the network, and the default keeps the test quiet",
    "station.data_dir": "moves the library to another folder",
    "station.portable": "moves the library to another folder",
    "station.port": "the command line sets the port",
    "camera.device_id": "selects a real device",
    "audio.device_id": "selects a real device",
}

# The settings before the first session. The name of the lane replaces the
# host name of the computer, which the station stores in each session.
START_SETTINGS = {
    "station": {"lane_name": "Lane 7", "lane_number": 7},
    "calibration": {"mpi_shots": 3},
}

# A fixture with these values does not show which former gate set a newer
# station converts (docs/14, appendix A, "Conversion"). Only the set of the
# newest session and G7 of `cartridge` change.
SKIPPED_GATES = re.compile(r"shot\.gates\.(dry\.G\d|air\.G7|cartridge\.G[1-6])")

# Values for settings that the schema does not describe sufficiently, and
# values that a later conversion must keep different from each other or in
# the range of the new setting.
FIXED_SETTINGS = {
    "d1.r_max_px": 200,
    "d1.r_min_px": 16,
    "d2.inlier_tol_px": 1.6,
    "gate.jump_px": 8.0,
    "shot.delay_us.dry": 1000,
    "shot.delay_us.air": 2000,
    "shot.delay_us.live": 2000,
    "shot.delay_us.cartridge": 3000,
    "storage.min_free_mb": 300,
    "calibration.reference_px": [321.5, 238.5],
    "calibration.zero_mm": [0.4, -0.3],
    "calibration.scale_locked_px_per_mm": 1.8,
    "camera.controls": {"focus_absolute": 12},
    "camera.format": "MJPG",
    "camera.fps": 60,
    "coach.quick_tags": ["early", "Grüße", "good hold"],
    "detector.consensus_set": ["D1", "D2"],
    "display.group_overlay": ["mpi"],
    "display.paper_color": "#f0e8d8",
    "display.trace_colors": {
        "before": "#102030",
        "after": "#405060",
        "intervals": [],
    },
    "lens.focal_mm": 12.5,
    "lens.focal_px": 2100.0,
    "lens.pixel_pitch_mm": 0.003,
    "network.qr_host": "lane7.local",
    "tools.discipline": "10m_air_rifle",
}


class Refused(Exception):
    """An HTTP error answer of the station."""


class Station:
    """One released station with its own folders."""

    def __init__(self, binary, folder, port):
        self.folder = folder
        self.port = port
        env = {k: v for k, v in os.environ.items() if not k.startswith("OOSST_")}
        env.update(
            HOME=str(folder),
            XDG_DATA_HOME=str(folder / "data"),
            XDG_CONFIG_HOME=str(folder / "config"),
            OOSST_HISTORY_PATH=str(folder / "oosst.db"),
            OOSST_SETTINGS_PATH=str(folder / "station-settings.v1.json"),
            OOSST_APP_SETTINGS_PATH=str(folder / "app-settings.json"),
            OOSST_NO_TRAY="1",
        )
        self.log = open(folder / "station.log", "ab")
        self.process = subprocess.Popen(
            [str(binary), "--no-open", "--no-tray", "--port", str(port)]
            + ["--simulate", str(SCENARIO)],
            env=env,
            cwd=folder,
            stdout=self.log,
            stderr=subprocess.STDOUT,
        )
        wait_for("the start of the station", 30, self.is_up)

    def is_up(self):
        if self.process.poll() is not None:
            sys.exit(f"the station stopped: {self.folder / 'station.log'}")
        try:
            return self.get("/info")
        except (OSError, Refused):
            return None

    def raw(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(
            f"http://127.0.0.1:{self.port}{API}{path}", data=data, method=method
        )
        if data is not None:
            request.add_header("Content-Type", "application/json")
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return answer.read()
        except urllib.error.HTTPError as error:
            text = error.read().decode(errors="replace")
            raise Refused(f"{method} {path}: {error.code} {text}") from None

    def call(self, method, path, body=None):
        return json.loads(self.raw(method, path, body) or b"null")

    def get(self, path):
        return self.call("GET", path)

    def action(self, name, **args):
        return self.call("POST", "/session/action", {"name": name, "args": args})

    def stop(self):
        """Stops the station as the user does, so that it closes the library."""
        if self.process.poll() is None:
            self.process.send_signal(signal.SIGTERM)
            try:
                self.process.wait(30)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.log.close()


def wait_for(what, seconds, check, pause=0.1):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = check()
        if result:
            return result
        time.sleep(pause)
    sys.exit(f"timeout: {what}")


# --- The released archive -------------------------------------------------


def fetch(version, folder):
    """Downloads the archive of the release and checks its SHA-256."""
    name = f"oosst-{version}-linux-x86_64.tar.gz"
    for file in (name, "SHA256SUMS"):
        with urllib.request.urlopen(f"{RELEASES}/v{version}/{file}") as answer:
            (folder / file).write_bytes(answer.read())
    return folder / name


def unpack(archive, folder):
    sums = (archive.parent / "SHA256SUMS").read_text()
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if not re.search(rf"^{digest} [ *]{re.escape(archive.name)}$", sums, re.M):
        sys.exit(f"{archive.name} does not agree with SHA256SUMS")
    with tarfile.open(archive) as tar:
        tar.extractall(folder, filter="data")
    return next(folder.glob("*/oosst-station"))


# --- The user data ----------------------------------------------------------


def make_people_and_library(station):
    """The shooter, the equipment, the target and the preset."""
    shooter = station.call(
        "POST",
        "/shooters",
        {
            "name": "Ana Example",
            "handedness": "left",
            "dominant_eye": "right",
            "birth_year": 1990,
            "notes": "Fixture shooter: šđž",
        },
    )
    current = station.get("/equipment")["current_id"]
    station.call(
        "PATCH",
        f"/equipment/{current}",
        {"name": "Air pistol", "gun_type": "air_pistol", "shooter_id": shooter["id"]},
    )
    # The width of 1280 px converts a value in px to % of the image width.
    limits = station.get("/settings/app")["settings"]["d1"]
    largest = {"r_max_px": 400} if "r_max_px" in limits else {"r_max_pct": 30.0}
    second = station.call(
        "POST",
        "/equipment",
        {
            "name": "Second pistol",
            "gun_type": "pistol_22",
            "notes": "Fixture profile",
            "projectile_mm": 5.6,
            "camera": {
                "mode": {
                    "fourcc": "MJPG",
                    "width": 1280,
                    "height": 720,
                    "interval_numerator": 1,
                    "interval_denominator": 60,
                },
                "controls": {"focus_absolute": 12},
            },
            "detection": {"d1": {"threshold": 95, **largest}},
            "audio": {"audio": {"abs_threshold_db": -25.0}},
        },
    )
    target = station.get(f"/targets/{TARGET}")
    target.pop("id")
    target["name"] = "Club target"
    target["default_projectile_diameter_mm"] = 5.0
    target = station.call("POST", "/targets", target)
    preset = station.get("/presets/free_training")
    preset.pop("id")
    preset["name"] = "Club training"
    preset["phases"][0].update(label="Club", series_size=3)
    preset = station.call("POST", "/presets", preset)
    try:
        station.call("PUT", "/comparisons", COMPARISONS)
    except Refused:
        # A release before 0.10.0 has no imported results.
        pass
    return {
        "shooter": shooter["id"],
        "equipment": current,
        "second_equipment": second["id"],
        "target": target["id"],
        "preset": preset["id"],
    }


def wait_for_shots(station, count, seconds):
    def shots():
        found = station.get("/session")["shots"]
        return found if len(found) >= count else None

    return wait_for(f"{count} shots", seconds, shots)


def zero_with_the_wizard(station):
    """The zeroing step of the wizard: it stores a calibration version also
    in simulator mode."""
    station.call("POST", "/calibration/wizard", {"step": "zeroing"})

    def accept():
        try:
            return station.call("POST", "/calibration/wizard/accept")
        except Refused:
            # Not sufficient shots yet.
            return None

    wait_for_shots(station, 1, 60)
    # The sound of one shot is sufficient, and a sound needs 58 kB.
    station.call("PATCH", "/settings/app", nested("audio.save_snippets", "off"))
    answer = wait_for("the zero shots", 90, accept)
    if answer["version"] is None:
        sys.exit(f"the wizard stored no version: {answer}")
    if answer["active"]:
        station.call("DELETE", "/calibration/wizard")


def camera_session(station, ids):
    """Session 1: the simulated camera and microphone, a zero, a correction
    of the last shot, a deleted shot, an excluded shot and notes."""
    session = station.call(
        "POST",
        "/session",
        {
            "title": "Morning training",
            "target_id": TARGET,
            "input_mode": "camera",
            "shooter_id": ids["shooter"],
            "equipment_id": ids["equipment"],
            "preset": "quick_zero_then_free",
            "notes": "First note",
            "tags": ["fixture", "zero"],
            "conditions": {"light": "dim"},
        },
    )
    ident = session["session_id"]
    zero_with_the_wizard(station)
    if station.get("/session")["timer"]["kind"].get("phase") == "calibration":
        station.action("session.phase.next")
    count = len(station.get("/session")["shots"])
    wait_for_shots(station, count + 1, 60)
    station.call(
        "POST",
        "/session/correct-shot",
        {"x_mm": 2.0, "y_mm": -1.5, "scope": "from_shot"},
    )
    # Some samples with the corrected zero.
    time.sleep(2)
    shots = station.get("/session")["shots"]
    station.action("session.end")
    station.action("shot.delete", shot_id=shots[1]["id"])
    notes = f"/sessions/{ident}/annotations"
    station.call("POST", notes, {"shot_number": count + 1, "text": "flinch"})
    station.call("POST", notes, {"t_us": 2_000_000, "text": "Long hold"})
    return ident


def simulated_session(station, ids):
    """Session 2: simulated shots with the custom target and preset."""
    session = station.call(
        "POST",
        "/session",
        {
            "title": "Evening series",
            "target_id": ids["target"],
            "input_mode": "simulator",
            "shooter_id": ids["shooter"],
            "equipment_id": ids["second_equipment"],
            "preset": ids["preset"],
            "tags": ["evening"],
        },
    )

    def shots():
        try:
            station.action("sim.shot")
        except Refused:
            # The simulated aim is outside the target between two shots.
            pass
        found = station.get("/session")["shots"]
        return found if len(found) >= 3 else None

    time.sleep(3)
    shots = wait_for("the simulated shots", 180, shots, pause=3)
    station.action("session.end")
    station.action("shot.exclude", shot_id=shots[1]["id"])
    return session["session_id"]


# --- The settings -----------------------------------------------------------


def leaves(value, prefix=""):
    """The settings document as a map of dotted keys. An empty object is a
    value."""
    found = {}
    for name, item in value.items():
        if isinstance(item, dict) and item:
            found.update(leaves(item, f"{prefix}{name}."))
        else:
            found[prefix + name] = item
    return found


def nested(key, value):
    for name in reversed(key.split(".")):
        value = {name: value}
    return value


class Schema:
    """The settings schema of the release."""

    def __init__(self, document):
        self.document = document

    def resolve(self, node):
        node = dict(node)
        while "$ref" in node:
            name = node.pop("$ref").rsplit("/", 1)[1]
            node = {**self.document["$defs"][name], **node}
        return node

    def leaf(self, key):
        node = self.document
        for name in key.split("."):
            node = self.resolve(node).get("properties", {}).get(name)
            if node is None:
                return {}
        return self.resolve(node)

    def variants(self, node):
        """The node and each variant of `anyOf` and `oneOf`."""
        node = self.resolve(node)
        found = [node]
        for name in ("anyOf", "oneOf"):
            for item in node.get(name, []):
                found += self.variants(item)
        return found


def other_values(schema, key, default):
    """Values that are not the default, the best one first."""
    if key in FIXED_SETTINGS:
        return [FIXED_SETTINGS[key]]
    if isinstance(default, bool):
        return [not default]
    values = []
    for node in schema.variants(schema.leaf(key)):
        names = node.get("enum", [node["const"]] if "const" in node else [])
        values += [name for name in names if name not in (None, default)]
        kinds = node.get("type", [])
        kinds = [kinds] if isinstance(kinds, str) else kinds
        if "boolean" in kinds and default is None:
            values.append(True)
        if not {"integer", "number"} & set(kinds):
            continue
        low, high = node.get("minimum"), node.get("maximum")
        start = default if isinstance(default, (int, float)) else low
        if start is None:
            continue
        if low is None and high is None:
            values.append(start + 1)
        for end in (high, low):
            if end is None or end == start:
                continue
            for part in (0.1, 0.25, 0.5, 1.0):
                value = start + (end - start) * part
                if "integer" in kinds:
                    value = int(value) | 1 if node.get("x-odd") else int(value)
                else:
                    value = round(value, 2)
                if value != default:
                    values.append(value)
    return values


def change_settings(station, ids):
    """Changes each setting to another value. Gives the effective value of
    each changed setting, and the settings that stay, with the reason."""
    schema = Schema(station.get("/settings/schema"))
    station.call(
        "PATCH",
        "/settings/app",
        nested("session.default_preset", ids["preset"]),
    )
    before = leaves(station.get("/settings/app")["settings"])
    changed = ("session.default_preset", "station.lane_name", "station.lane_number")
    kept = {}
    for key, default in before.items():
        if key in changed:
            continue
        if key in SKIPPED_SETTINGS:
            kept[key] = SKIPPED_SETTINGS[key]
            continue
        if SKIPPED_GATES.fullmatch(key):
            kept[key] = "keeps the default, so that the gate sets differ"
            continue
        reasons = ["no other value known"]
        for value in other_values(schema, key, default):
            try:
                station.call("PATCH", "/settings/app", nested(key, value))
                break
            except Refused as error:
                reasons.append(str(error))
        else:
            kept[key] = reasons[-1]
    return kept


# --- The facts ----------------------------------------------------------------


def recorded_bytes(kind, data):
    """The chunks of a stream without the derived values (docs/16, section
    5). A recompute makes x and y of each `aim.v1` record again from the raw
    detection, so these two fields are 0 here."""
    if kind != "aim.v1":
        return data
    data = bytearray(data)
    start = 0
    while start < len(data):
        # Each chunk has its length as `u32` before it (docs/17, section 4.6).
        _, magic, _, size, count = struct.unpack_from("<I4sHHI", data, start)
        if magic != b"OSC1" or size != 28:
            sys.exit(f"unknown aim chunk: {magic!r}, {size} bytes for a record")
        start += 4 + 32
        for _ in range(count):
            data[start + 4 : start + 12] = bytes(8)
            start += size
    return bytes(data)


def digest(data):
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def session_facts(station, ident):
    """What the station gives for a stored session."""
    base = f"/sessions/{ident}"
    facts = {"session": station.get(base)}
    for name in ("series", "phases", "episodes", "annotations", "audit", "streams"):
        facts[name] = station.get(f"{base}/{name}")
    facts["shots"] = station.get(f"{base}/shots?include_deleted=true")
    facts["sound_events"] = station.get(f"{base}/sound-events")
    facts["chunks"] = {
        stream["id"]: digest(
            recorded_bytes(
                stream["kind"],
                station.raw("GET", f"{base}/streams/{stream['id']}/chunks"),
            )
        )
        for stream in facts["streams"]
    }
    facts["attachments"] = {
        event["snippet_attachment_id"]: digest(
            station.raw("GET", f"{base}/attachments/{event['snippet_attachment_id']}")
        )
        for event in facts["sound_events"]
        if event["snippet_attachment_id"]
    }
    detail = station.get(f"/history/sessions/{ident}")
    # The other parts have the same rows.
    del detail["target"]
    for name in ("shots", "episodes", "audit", "sound_events"):
        del detail["snapshot"][name]
    facts["detail"] = detail
    return facts


def lookup(document, key):
    for name in key.split("."):
        document = document[name]
    return document


def comparisons(station):
    try:
        return station.get("/comparisons")
    except (Refused, ValueError):
        # An old release gives its start page for an unknown path.
        return None


def changed_settings(station):
    """The effective value and the layer of each setting without its
    default value."""
    answer = station.get("/settings/app")
    values = answer["settings"]
    return {
        key: {"value": lookup(values, key), "source": answer["sources"][key]}
        for key in sorted(answer["sources"])
    }


def facts(station, version, sessions):
    calibration = []
    for profile in station.get("/calibration-profiles")["profiles"]:
        versions = station.get(f"/calibration-profiles/{profile['id']}/versions")
        calibration.append({"profile": profile, **versions})
    return {
        "schema": "oosst.release_fixture.v1",
        "version": version,
        "settings": changed_settings(station),
        "shooters": station.get("/shooters?include_archived=true")["shooters"],
        "equipment": station.get("/equipment"),
        "targets": [
            station.get(f"/targets/{row['id']}")
            for row in station.get("/targets")
            if row["source"] == "custom"
        ],
        "presets": [
            station.get(f"/presets/{row['id']}")
            for row in station.get("/presets")
            if row["source"] == "custom"
        ],
        "calibration": calibration,
        "comparisons": comparisons(station),
        "sessions": [session_facts(station, ident) for ident in sessions],
    }


# --- The files ------------------------------------------------------------------


def compress(data):
    """The zstd module came with Python 3.14."""
    try:
        from compression import zstd

        return zstd.compress(data, level=19)
    except ImportError:
        command = ["zstd", "-19", "--stdout", "--quiet"]
        return subprocess.run(command, input=data, stdout=subprocess.PIPE, check=True).stdout


def library(path):
    """The bytes of the library, with the changes of its write-ahead log."""
    database = sqlite3.connect(path)
    database.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    database.close()
    return path.read_bytes()


def pretty(value, pad=""):
    """The JSON text with a short value on one line."""
    text = json.dumps(value, sort_keys=True, ensure_ascii=False)
    if len(pad) + len(text) <= 160 or not isinstance(value, (dict, list)):
        return text
    inner = pad + " "
    if isinstance(value, dict):
        rows = [f"{json.dumps(key)}: {pretty(value[key], inner)}" for key in sorted(value)]
        start, end = "{}"
    else:
        rows = [pretty(item, inner) for item in value]
        start, end = "[]"
    return start + ",".join(f"\n{inner}{row}" for row in rows) + f"\n{pad}{end}"


def json_text(value):
    return f"{pretty(value)}\n".encode()


def check_private(name, data):
    """No text of this computer or of its user may be in a fixture."""
    private = {socket.gethostname(), pathlib.Path.home().name, str(pathlib.Path.home())}
    for text in private:
        if len(text) > 2 and text.lower().encode() in data.lower():
            sys.exit(f"{name} contains the private text {text!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("version", help="for example 0.10.0")
    parser.add_argument(
        "--archive",
        type=pathlib.Path,
        help="a downloaded archive, with SHA256SUMS in its folder",
    )
    parser.add_argument("--port", type=int, default=18690)
    parser.add_argument(
        "--out", type=pathlib.Path, help="default: testdata/releases/<version>"
    )
    options = parser.parse_args()
    out = options.out or ROOT / "testdata/releases" / options.version
    if out.exists() and any(out.iterdir()):
        sys.exit(f"{out} is not empty. A fixture of a release does not change.")
    work = pathlib.Path(tempfile.mkdtemp(prefix="oosst-release-fixture-"))
    for name in ("archive", "station"):
        (work / name).mkdir()
    archive = options.archive or fetch(options.version, work / "archive")
    binary = unpack(archive, work / "archive")
    station = Station(binary, work / "station", options.port)
    try:
        version = station.get("/info")["version"]
        if version != options.version:
            sys.exit(f"the station is version {version}")
        station.call("PATCH", "/settings/app", START_SETTINGS)
        station.call("PUT", "/settings/trace", {"outside_hold_ms": 2200})
        ids = make_people_and_library(station)
        sessions = [camera_session(station, ids)]
        sessions.append(simulated_session(station, ids))
        second = {
            "id": ids["second_equipment"],
            "settings": changed_settings(station),
        }
        station.call("PUT", "/equipment/current", {"id": ids["equipment"]})
        kept = change_settings(station, ids)
        # In simulator mode, the station does not write this file.
        camera = station.get("/settings")
        # The facts are what the released station reads from its own files.
        station.stop()
        station = Station(binary, work / "station", options.port)
        found = facts(station, version, sessions)
        export = station.raw("GET", f"/history/sessions/{sessions[0]}/export.oosst")
    finally:
        station.stop()
    found["camera_settings"] = camera
    found["second_profile"] = second
    found["unchanged_settings"] = kept
    settings = (work / "station/app-settings.json").read_bytes()
    schema = json.loads(settings)["schema"].removeprefix("oosst.")
    files = {
        "expected.json": json_text(found),
        f"{schema}.json": settings,
        "station-settings.v1.json": json_text(camera),
        "oosst.db.zst": library(work / "station/oosst.db"),
        "session.oosst.zst": export,
    }
    for name, data in files.items():
        check_private(name, data)
    out.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        data = compress(data) if name.endswith(".zst") else data
        (out / name).write_bytes(data)
        print(f"{len(data):8} {out / name}")
    for key, reason in kept.items():
        print(f"not changed: {key}: {reason}")
    shutil.rmtree(work)


if __name__ == "__main__":
    main()
