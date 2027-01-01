# Sensors

A sensor on your body or on the gun can show more than the aiming trace: your heart rate, your breath, the movement of the gun and the force on the trigger. OOSST saves these values together with the trace.

**This version has no support for a real sensor yet.** You can try all functions with the simulated sensors. The section **Sensors** shows only on a station that has a way to connect a sensor.

## Before you start

- You need the role **Owner** to select or to forget a sensor.
- Turn on the [advanced mode](settings.md#simple-and-advanced-mode). The simple mode does not show the settings of the sensors.
- To try the simulated sensors, download the file `sensors_ap10.json` from the folder `testdata/scenarios` of the OOSST project. Then start the station with it: `oosst-station --simulate sensors_ap10.json`. See [Run a command of OOSST](../troubleshooting.md#run-a-command-of-oosst).

## Select a sensor

1. Open Settings → **Camera** and go to **Devices**.
2. Set **Use external sensors** to on. Each sensor that OOSST finds has a card.
3. Click **Select** on the card of your sensor. The card shows **Connected**.

OOSST connects only to a sensor that you select. It connects to it again after a restart. To stop this, click **Forget**.

The card shows:

- the battery and the signal, when the sensor sends them
- the rate of each value, for example "Trigger force · 1000 Hz"
- lost samples. A few lost samples are not a problem. If the number increases all the time, bring the sensor nearer to the computer.
- the clock. "Clock: fine" and "Clock: medium" are sufficient to compare the value with the shot. "Clock: coarse" shows the correct trend, but the time of the values is not exact.

If a selected sensor is not connected, the readiness check shows **Check** and the name of the sensor. You can start a session without the sensor.

## See the values while you shoot

1. In Settings → **Camera** → **Devices**, set **Show the sensor values in Live (this browser)** to on.
2. Start a session. The Live view shows the newest value of each sensor.

The Coach view has the panel **Sensors**. Click **Edit layout** to show it.

**no data** shows when the last value is older than 5 seconds.

## See the values of a shot

1. Open **History** and select a session.
2. Click the replay button of a shot.
3. Go to the lanes below the trace. Each value has one lane, and the time 0 is the shot.

A lane with the text "time not exact" is from a sensor with a coarse clock.

## Who sees the values

Heart rate, breath and ECG are data about your body. Only the owner sees them. A coach, a viewer and the range hub do not get them. The [session file](exports.md) does not contain them.
