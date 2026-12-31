#!/usr/bin/env python3
"""Checks whether a board, for example a Raspberry Pi, is fast enough for an OOSST lane station.

Run it on the board. It needs only Python 3 and the OOSST program:

    python3 board-check.py                      # simulated camera, about 8 minutes
    python3 board-check.py --quick              # about 2 minutes
    python3 board-check.py --camera             # the connected USB camera; put a lit target in view
    python3 board-check.py --modes "MJPG 640x480 100" "MJPG 1280x720 30"

The test uses its own station with its own data in a temporary folder and its own port. It does not
read or change your settings and your library. A station that runs on the same board changes the
result, so the test stops with a message. --stop-service stops the service `oosst` for the time of
the test and starts it again. The table goes to the screen, and --json <file> also writes the values.
"""
import argparse
import glob
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

TARGET = 'issf_10m_air_pistol'
SIMULATED = ['MJPG 640x480 30', 'MJPG 640x480 60', 'MJPG 640x480 100', 'YUYV 640x480 100']
# NFR-LAT-001: 25 ms and one frame period.
LATENCY_MS = 25
# A camera rate below this part of the selected rate is low.
RATE = 0.97


def text(path):
    try:
        return pathlib.Path(path).read_text().strip('\0\n ')
    except OSError:
        return None


def command(*arguments):
    try:
        return subprocess.run(arguments, capture_output=True, text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ''


def board():
    """The facts that a result needs."""
    memory = next((line.split()[1] for line in (text('/proc/meminfo') or '').splitlines()
                   if line.startswith('MemTotal')), '0')
    release = dict(line.split('=', 1) for line in (text('/etc/os-release') or '').splitlines() if '=' in line)
    return {
        'board': text('/proc/device-tree/model') or 'unknown board',
        'system': f"{release.get('PRETTY_NAME', 'unknown system').strip(chr(34))}, {os.uname().machine}",
        'cores': os.cpu_count(),
        'memory_mb': int(memory) // 1024,
        'governor': text('/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor'),
    }


def heat():
    """The temperature in °C and the throttle bits of the Raspberry Pi firmware."""
    celsius = text('/sys/class/thermal/thermal_zone0/temp')
    bits = command('vcgencmd', 'get_throttled').partition('=')[2]
    return {'celsius': int(celsius) / 1000 if celsius else None, 'throttled': bits or None}


def throttle_text(bits):
    names = {0: 'low supply voltage now', 1: 'clock limited now', 2: 'slower now because of heat or voltage',
             3: 'temperature limit now', 16: 'low supply voltage', 17: 'clock limited',
             18: 'slower because of heat or voltage', 19: 'temperature limit'}
    value = int(bits or '0x0', 16)
    return ', '.join(name for bit, name in names.items() if value >> bit & 1)


class Station:
    """An isolated station."""

    def __init__(self, program, port, arguments, settings=None):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix='oosst-board-'))
        folder = str(self.folder)
        environment = dict(os.environ, HOME=folder, XDG_DATA_HOME=f'{folder}/data', XDG_CONFIG_HOME=f'{folder}/config',
                           OOSST_NO_TRAY='1', OOSST_HISTORY_PATH=f'{folder}/oosst.db',
                           OOSST_SETTINGS_PATH=f'{folder}/settings.json', OOSST_APP_SETTINGS_PATH=f'{folder}/app.json')
        if settings:
            (self.folder / 'settings.json').write_text(json.dumps(settings))
        self.url = f'http://127.0.0.1:{port}/api/v1'
        self.log = open(self.folder / 'log', 'w')
        self.process = subprocess.Popen([program, '--no-open', '--no-tray', '--port', str(port), *arguments],
                                        env=environment, stdout=self.log, stderr=subprocess.STDOUT)
        end = time.monotonic() + 60
        while True:
            try:
                self.call('GET', '/info')
                return
            except OSError:
                if self.process.poll() is not None or time.monotonic() > end:
                    log = (self.folder / 'log').read_text()[-1500:]
                    self.stop()
                    sys.exit(f'The test station did not start:\n{log}')
                time.sleep(0.1)

    def call(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.url + path, data, {'content-type': 'application/json'}, method=method)
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                return json.loads(answer.read() or b'null')
        except urllib.error.HTTPError as error:
            raise RuntimeError(f'{method} {path}: {error.code} {error.read().decode(errors="replace")[:300]}') from None

    def cpu_seconds(self):
        fields = text(f'/proc/{self.process.pid}/stat').rpartition(')')[2].split()
        return (int(fields[11]) + int(fields[12])) / os.sysconf('SC_CLK_TCK')

    def memory_mb(self):
        lines = (text(f'/proc/{self.process.pid}/status') or '').splitlines()
        return next((int(line.split()[1]) // 1024 for line in lines if line.startswith('VmHWM')), None)

    def stop(self):
        self.process.terminate()
        try:
            self.process.wait(30)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.log.close()
        shutil.rmtree(self.folder, ignore_errors=True)


def scenario(mode, in_view):
    """A slow movement over the target, or a camera that never sees the target. The simulated camera
    draws 1 s of images before the start, so its own work does not count."""
    fourcc, width, height, fps = mode
    path = [{'t_s': i * 0.25, 'x_mm': (-1) ** i * 3 if in_view else 1000, 'y_mm': (i % 3 - 1) * 3}
            for i in range(1400)]
    return {
        'name': 'Board check', 'seed': 42, 'duration_s': 360, 'fps': fps,
        'format': 'MJPEG' if fourcc == 'MJPG' else fourcc, 'resolution': [width, height],
        'target_id': TARGET, 'px_per_mm': 1.7 * height / 480,
        'lighting': {'paper': 200, 'black': 25, 'gradient': 20, 'noise_sigma': 3},
        'exposure_us': 1500, 'mjpeg_quality': 80, 'camera': {'frame_loop': fps},
        'shots': {'count': 0, 'fire_mode': 'dry'}, 'script': {'path': path, 'shots': []},
        'audio': {'rate': 48000, 'click_db': -12, 'noise_db': -60, 'av_offset_ms': 0.0},
    }


def parse_mode(value):
    try:
        fourcc, size, fps = value.split()
        width, height = size.split('x')
        return fourcc, int(width), int(height), int(fps)
    except ValueError:
        sys.exit(f'A mode has the form "MJPG 640x480 60", not "{value}".')


def real_camera(program, port, wanted):
    """The id of the camera `wanted` and its frame intervals by mode. Without a name: the only USB camera."""
    station = Station(program, port, [])
    try:
        answer = station.call('GET', '/devices/cameras')
        found = [item['id'] for item in (answer if isinstance(answer, list) else answer['cameras'])]
        usb = [name for name in found if name.startswith('usb-')] or found
        camera = usb[0] if wanted == 'auto' and len(usb) == 1 else wanted
        if camera not in found:
            sys.exit('Select a camera with --camera <id>. Connected cameras:\n  ' + ('\n  '.join(found) or 'none'))
        formats = station.call('GET', f'/devices/cameras/{camera}/modes')['formats']
    finally:
        station.stop()
    return camera, {
        (form['fourcc'], size['width'], size['height'], round(rate['fps'])):
            (rate['interval_numerator'], rate['interval_denominator'])
        for form in formats for size in form['sizes'] for rate in size['frame_rates']
    }


def real_settings(camera, mode):
    """The settings of a station with a calibration for the camera."""
    _, width, height, _ = mode
    calibration = {'target_id': TARGET, 'px_per_nominal_mm': width / 200, 'image_width': width,
                   'image_height': height, 'zero_x_mm': 0.0, 'zero_y_mm': 0.0}
    return {'schema_version': 1, 'selected_device_id': camera, 'calibrations': {f'{camera}|{TARGET}': calibration}}


def measure(options, mode, in_view, camera, intervals):
    """One mode. Returns the values of the row. Without `camera`, the camera is simulated."""
    fourcc, width, height, fps = mode
    real = camera is not None
    if real:
        station = Station(options.station, options.port, [], real_settings(camera, mode))
    else:
        file = tempfile.NamedTemporaryFile('w', suffix='.json', delete=False)
        with file:
            json.dump(scenario(mode, in_view), file)
        station = Station(options.station, options.port, ['--simulate', file.name])
        os.unlink(file.name)
    try:
        if real:
            numerator, denominator = intervals[mode]
            station.call('PUT', f'/devices/cameras/{camera}/mode',
                         {'fourcc': fourcc, 'width': width, 'height': height,
                          'interval_numerator': numerator, 'interval_denominator': denominator})
        else:
            answer = station.call('GET', '/devices/cameras')
            camera = (answer if isinstance(answer, list) else answer['cameras'])[0]['id']
            station.call('PUT', '/settings/camera', {'device_id': camera})
        station.call('POST', '/session', {'title': 'Board check', 'target_id': TARGET, 'input_mode': 'camera'})
        time.sleep(options.warm_up)
        performance = f'/devices/cameras/{camera}/performance'
        first, cpu, start = station.call('GET', performance), station.cpu_seconds(), time.monotonic()
        time.sleep(options.seconds)
        last, cpu, seconds = station.call('GET', performance), station.cpu_seconds() - cpu, time.monotonic() - start
        latency = (station.call('GET', '/diagnostics').get('session') or {}).get('aim_latency_ms') or {}

        def grown(name):
            return (last.get(name) or 0) - (first.get(name) or 0)

        tracked = ((last.get('tracker') or {}).get('valid') or 0) - ((first.get('tracker') or {}).get('valid') or 0)
        frames = max(1, grown('processed'))
        return {
            'mode': f'{fourcc} {width}x{height} {fps}', 'in_view': in_view, 'seconds': round(seconds),
            'camera_fps': round(grown('captured') / seconds, 1), 'processed_fps': round(grown('processed') / seconds, 1),
            'dropped': grown('pipeline_drops'), 'camera_gaps': grown('driver_gaps'),
            'tracked_percent': round(100 * tracked / frames), 'frame_ms': round((last.get('processing_mean_us') or 0) / 1000, 1),
            'latency_p95_ms': latency.get('p95'), 'cores_used': round(cpu / seconds, 2),
            'memory_mb': station.memory_mb(), **heat(),
        }
    finally:
        station.stop()


def problems(row, fps):
    """The reasons why a mode is too much for the board."""
    found = []
    if row['dropped']:
        found.append(f"{row['dropped']} dropped frames")
    if row['camera_fps'] < RATE * fps:
        found.append('the camera is slower than its mode')
    if row['in_view'] is not False and row['tracked_percent'] < 50:
        found.append('target not found')
    elif row['in_view'] is not False and (row['latency_p95_ms'] or 0) > LATENCY_MS + 1000 / fps:
        found.append(f"aim delay above {LATENCY_MS + 1000 / fps:.0f} ms")
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--station', default=shutil.which('oosst-station') or '/usr/bin/oosst-station',
                        help='the OOSST program (default: the installed one)')
    parser.add_argument('--camera', nargs='?', const='auto', metavar='ID', help='use a real camera')
    parser.add_argument('--modes', nargs='+', metavar='MODE', help='for example "MJPG 640x480 60"')
    parser.add_argument('--seconds', type=int, default=60, help='the time of each measurement')
    parser.add_argument('--quick', action='store_true', help='10 s for each measurement')
    parser.add_argument('--port', type=int, default=18200)
    parser.add_argument('--json', metavar='FILE', help='write the values to this file')
    parser.add_argument('--stop-service', action='store_true', help='stop the service `oosst` for the test')
    options = parser.parse_args()
    options.warm_up = 6
    if options.quick:
        options.seconds = 10
    if not os.access(options.station, os.X_OK):
        sys.exit(f'No OOSST program at {options.station}. Install OOSST, or use --station <file>.')

    restart = False
    if options.stop_service and command('systemctl', 'is-active', 'oosst') == 'active':
        subprocess.run(['sudo', 'systemctl', 'stop', 'oosst'], check=True)
        restart = True
    try:
        running = [path for path in glob.glob('/proc/[0-9]*/comm') if text(path) == 'oosst-station']
        if running:
            sys.exit('Another OOSST station runs on this board and changes the result. Stop it first, or use --stop-service.')
        camera, intervals = None, {}
        if options.camera:
            camera, intervals = real_camera(options.station, options.port, options.camera)
        # Without --modes, a camera uses each of its MJPEG rates of 640x480 from 30 frames/s.
        modes = [parse_mode(value) for value in options.modes or ([] if camera else SIMULATED)] or sorted(
            mode for mode in intervals if mode[:3] == ('MJPG', 640, 480) and mode[3] >= 30)
        missing = [mode for mode in modes if camera and mode not in intervals]
        if missing or not modes:
            names = '\n  '.join(f'{f} {w}x{h} {fps}' for f, w, h, fps in sorted(intervals))
            sys.exit(f'Select a mode of the camera with --modes. The camera has:\n  {names}')
        facts = {**board(), 'version': command(options.station, '--version').rpartition('\n')[2], 'camera': camera, 'before': heat()}
        print(f"{facts['board']}, {facts['memory_mb']} MB, {facts['system']}, {facts['version']}")
        print(f"{'Mode':<20} {'Target':<12} {'Frames/s':>8} {'Dropped':>8} {'Found':>6} {'ms/frame':>8} "
              f"{'Delay p95':>9} {'Cores':>6} {'°C':>4}  Result")
        rows = []
        for mode in modes:
            for in_view in [None] if options.camera else [True, False]:
                row = measure(options, mode, in_view, camera, intervals)
                row['problems'] = problems(row, mode[3])
                rows.append(row)
                name = {None: 'camera', True: 'in view', False: 'not in view'}[in_view]
                delay = '-' if row['latency_p95_ms'] is None else f"{row['latency_p95_ms']:.1f}"
                degrees = '-' if row['celsius'] is None else f"{row['celsius']:.0f}"
                print(f"{row['mode']:<20} {name:<12} {row['processed_fps']:>8} {row['dropped']:>8} {row['tracked_percent']:>5}% "
                      f"{row['frame_ms']:>8} {delay:>9} {row['cores_used']:>6} {degrees:>4}  "
                      f"{'; '.join(row['problems']) or 'good'}", flush=True)
        facts['after'] = heat()
        limits = throttle_text(facts['after']['throttled'])
        if limits:
            print(f'Since the start of the board: {limits}. Check the power supply and the cooling, then test again.')
        if options.json:
            pathlib.Path(options.json).write_text(json.dumps({**facts, 'rows': rows}, indent=2) + '\n')
    finally:
        if restart:
            subprocess.run(['sudo', 'systemctl', 'start', 'oosst'], check=False)
    return 1 if any(row['problems'] for row in rows) else 0


if __name__ == '__main__':
    sys.exit(main())
