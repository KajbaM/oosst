# Metrics reference

This page tells what each metric of OOSST is, how OOSST calculates it, and how you can use it in training.

## What it is

A metric is a value that OOSST calculates from your aiming trace and your shot. For example, the **Aiming time** is the time from the moment the aim entered the target card to the shot. OOSST calculates the metrics of each shot during the session. In History, OOSST can calculate them again with a different control time.

For each metric, this page gives:

- the name in OOSST and the short name of its column in the shot table,
- the id: the name of its column in the **Shots (CSV)** export (see [Exports](exports.md)),
- the unit,
- the time window that OOSST uses,
- how OOSST calculates the value,
- what the value tells you,
- how you can use the value in training.

The full formulas are in the design document [Metrics and analytics](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md). This document is for developers. It is in the source files of OOSST on GitHub, not in the help of the station. You need internet to open it.

## Why it matters

The score tells you where the shot went. The metrics tell you why. They show how steady you held, how you released the shot and what the gun did after the shot.

- The value of one shot can be random. Look at the mean of a series or of a session.
- Compare your values with your own earlier values. The values change with the discipline, the gun and the position.
- Change one thing at a time in your training. Then look at the metrics that this change can affect.

## How OOSST shows it

| Where | What you see |
|---|---|
| Live view, last shot | **T**, **10.0**, **S1** and **DA** of the last shot. |
| Live view, control time cards | **10.0**, **10a0**, **10.5**, **Speed**, **S2**, **L**, **Hold radius**, **AAP to centre**, **AAP to shot** and **Aiming T**. Before the shot, the cards show **LIVE**: the values as if you fire now. After the shot, the cards show **AT SHOT**: the values stop at the shot. **Control time** sets the control time of the cards. |
| Shot table | One column for each metric that you select with the column button. The header shows the short name. Put the mouse pointer on the header to see the full name. The default metric columns are **T**, **10.0**, **10a0**, **S1**, **S2** and **DA**. |
| History, **Metrics & graphs** | **Control window** shows the metrics of the session with a different control time. **Visible shot metrics** selects the metrics that show for the selected shot. **Metric preset** selects a set of metrics: **Aiming**, **Shot release** or **Scoring**. **Default** selects the default metrics again. When you change one metric, the select shows **Custom**. **Reset to default** sets all values of the panel to the defaults. |
| **Statistics** | The values of the group of shots, the trend chart, the series table, and a table with the averages of each metric: **Mean ± SD**, **Min to max** and **n** (the number of shots with a value). |
| **Charts** | A histogram of a metric, and the correlation of two metrics. See [Statistics and charts](statistics-and-charts.md). |
| Coach view | The shot drawer shows all metrics of the selected shot. See [Coach view on a tablet](coach-view.md). |
| History, **Non-shot episodes** | **Hold radius**, **Hold ratio** and **Sway frequency** of the steadiest second of each hold without a shot (the length is the control time). |

## Common terms

### Shot time and shot point

OOSST finds the shot from the sound: the click of the trigger in dry fire, or the bang in live fire. The shot time is the start of this sound. OOSST adds the A/V offset that the [A/V tap test](../setup/av-tap-test.md) measured. It also adds the shot delay of the fire kind of the shot (live or dry). The default shot delay is 0 ms.

The shot point is the aim point at the shot time. OOSST calculates it between the two camera images before and after the shot time. All time windows on this page start or stop at the shot time.

In a rapid-fire series, one trace can have more than one shot. The values of a shot then use only the trace after the previous shot. Thus a window can be shorter than usual, and OOSST can mark the shot with low coverage.

### Time windows

A time window is a part of the trace before or after the shot. This page gives a window in milliseconds (ms) from the shot time. For example, "−1000 ms to 0 ms" is the last second before the shot.

- A pre-shot window is a window that stops at the shot time.
- The control time is the main pre-shot window. Its length C is 1000 ms by default. Most hold values use the control time.
- Some metrics use a fixed pre-shot window. **S1 speed** always uses the last 1000 ms. **Settling** always uses the last 3000 ms. **Coordination slope** always uses the last 200 ms.
- The follow-through window is a window that starts at the shot time. Its length is 500 ms by default.

OOSST records the trace for 1500 ms after the shot by default (**Follow-through after the shot (ms)**). The follow-through window is in this part of the trace.

### Coverage

Sometimes the camera does not see the aim point for a short time. This is a gap in the trace. OOSST does not count the time of a gap as inside or outside a zone. The percent values use only the time with camera samples: the covered time.

The coverage is the covered time divided by the length of the window, in percent. When the coverage of the control time is less than 80 %, OOSST marks the shot with low coverage. History then shows **Low metric coverage**. The Live view shows a low-coverage message under the cards. The values of such a shot are less reliable.

### Time weights and smoothing

Each camera sample counts for the time until the next sample. Thus the values do not change with the frame rate of the camera. A sample before a gap counts only for a short time. The rest of the gap is not covered.

The speeds and the path lengths use smoothed aim positions. The smoothing is a moving average over 20 ms by default (**Speed smoothing (ms)**). It removes the small noise of the camera. Without it, the speeds would be too high. The smoothing uses only the samples in the window. Thus the movement after the shot does not change a pre-shot value.

### Average aiming point (AAP)

The AAP is the mean aim point during the control time. Each aim point counts for the time that the aim stayed there. The AAP shows where you held before the shot. It does not depend on where the shot went. The **AAP** button of the Live view shows the AAP on the target.

### Mean point of impact (MPI)

The MPI is the mean position of a group of shots. OOSST keeps one MPI for each group of shot kinds:

1. match shots and practice shots,
2. sighters,
3. calibration shots.

Thus your sighters do not move the MPI of your match shots. A deleted shot is not part of the MPI.

### Absolute-ten centre (10a centre)

The values **10a0 hold** and **10a5 hold** use a 10.0 zone around the centre of your group, not around the target centre. Thus they show how steady you held, also when your sights are not set correctly. The setting **Absolute-ten centre (10a)** selects the centre:

| Option | Centre | Notes |
|---|---|---|
| **MPI of the session** (default) | The MPI of all shots of the session in the same group of shot kinds, this shot included. | After each shot, OOSST calculates the values of the earlier shots again. At the end of the session, all values use the final MPI. |
| **MPI of the series** | The MPI of the shots of the same series. | Use it when you change the sights or the position between two series. |
| **MPI of the shots before** | The MPI of the earlier shots of the same group only. The first shot uses the target centre. | The value of a shot does not change after the shot. |
| **Average aiming point** | The AAP of this shot. | The value then shows only your hold around your own mean aim point. |

### The 10.0 zone, the 10.5 zone and the ring width

The 10.0 zone is the area where a shot scores 10.0 or more. Its radius is the radius of the 10 ring plus the radius of the pellet or bullet. The 10.5 zone is the area where a shot scores 10.5 or more. Its radius is half a ring width smaller.

The ring width is the distance between two ring lines. On the decimal scale, the score changes by 1.0 for each ring width. Thus you can compare a distance in mm with the ring width of your target.

| Target | Ring width | 10.0 zone radius | 10.5 zone radius |
|---|---|---|---|
| 10 m Air Rifle | 2.5 mm | 2.5 mm | 1.25 mm |
| 10 m Air Pistol | 8.0 mm | 8.0 mm | 4.0 mm |
| 50 m Rifle | 8.0 mm | 8.0 mm | 4.0 mm |

### Units and directions

- Distances are in millimetres (mm) on the full-size target. On a reduced target at a shorter distance, OOSST converts all values to the full-size target. Thus you can compare the values of different distances.
- Speeds are in millimetres per second (mm/s) on the full-size target.
- Directions are in degrees (deg), clockwise from 12 o'clock: 0 is up, 90 is right, 180 is down and 270 is left.
- The average of directions is the mean direction: shots at 350 and 10 give 0, not 180. When the directions cancel out, for example 0 and 180, there is no average.
- x is the horizontal position: positive to the right. y is the vertical position: positive up. The target centre is x = 0, y = 0.
- A metric shows `--` when OOSST cannot calculate it, for example when the window has no camera samples. The other metrics of the shot keep their values.

## Settings for the metrics

The settings are in Settings → **Scoring and display** → **Metrics**. They show only in the advanced mode. See [Simple and advanced mode](settings.md#simple-and-advanced-mode). A change applies to the next session. A saved session keeps the settings that it had at its start. To see a saved session with a different control time, use **Control window** in History.

| Setting | Default | Range | What it changes |
|---|---|---|---|
| **Control time C (ms)** | 1000 | 200 to 5000 | The length of the control time. |
| **S2 window (ms)** | 250 | 50 to 1000 | The window of **S2 speed**, **L250 path** and **S2 coverage**. |
| **Aiming zone for the aiming time** | **Target card** | **Target card**, **Scoring area**, **Two times the black**, **Whole episode** | Where the **Aiming time** starts. |
| **Absolute-ten centre (10a)** | **MPI of the session** | See the table above. | The centre of **10a0 hold** and **10a5 hold**. |
| **DA distance** | **Centre to shot** | **Centre to shot**, **Average aiming point to shot**, **MPI to shot** | What **DA distance** (DA) measures. |
| **Speed smoothing (ms)** | 20 | 0 to 100 | The smoothing of the speeds and the path lengths. |
| **Follow-through window (ms)** | 500 | 100 to 1500 | The window of **Follow-through speed** and **Follow-through return**. |
| **Release quality weights (experimental score)** | See **Release quality** below. | Not limited | The weights of **Release quality**. |

In Settings → **Scoring and display**, two settings of the form **Trace recording** also change the metrics:

- **Gap that ends an aiming episode (ms)** (default 1500 ms) changes where the **Aiming time** starts.
- **Follow-through after the shot (ms)** (default 1500 ms) sets how much of the trace OOSST records after the shot. Keep it longer than the **Follow-through window (ms)**.

## Aiming time and pace

Full formulas: [design document, section 2.1](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#21-aiming-time-t).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **Aiming time** | **T** | `aiming_time_s` | s | From the start of the last stay in the aiming zone to the shot |
| **Shot interval** | **Δt** | `interval_s` | s | From the previous shot to this shot |

### Aiming time

*Calculation.* OOSST examines the trace backward from the shot time. It finds where the last continuous stay of the aim in the aiming zone started. The aiming time is the time from that point to the shot. A gap in the trace that is shorter than **Gap that ends an aiming episode (ms)** does not stop the stay.

The setting **Aiming zone for the aiming time** selects the zone:

- **Target card** (default): the rectangle of the target card.
- **Scoring area**: the circle of the outermost ring, plus the radius of the pellet or bullet.
- **Two times the black**: a circle with two times the radius of the black aiming area.
- **Whole episode**: the aiming time starts when the camera first sees the target in this episode.

*Values.* There is no single correct value. A short aiming time can show a hurried shot. A long aiming time can show that you held too long, and that your hold became worse.

*Use in training.* Find the range of aiming times that gives your best scores. Use **Charts** → **Score by aiming time**, and the correlation of **Aiming time** and the score. When your scores decrease after a certain aiming time, do not continue to aim. Lower the gun before that time and start again.

### Shot interval

*Calculation.* The time from the previous shot to this shot. The previous shot is the latest earlier shot that counts in the results. OOSST does not use deleted, excluded, rejected and calibration shots as the previous shot. The first shot has no value.

*Values.* The interval shows your rhythm. Equal intervals show a constant routine.

*Use in training.* Use the shot interval to train a constant routine, and to check your pace in a timed match. **Statistics** shows the **Interval stability** of the scope. The **Intervals** scope graph shows your rhythm.

## Hold in the ten

Full formulas: [design document, section 2](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#2-classic-shot-parameters-shot-table-columns).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **10.0 hold** | **10.0** | `p10_0` | % | Control time |
| **10a0 hold** | **10a0** | `p10a0` | % | Control time |
| **10.5 hold** | **10.5** | `p10_5` | % | Control time |
| **10a5 hold** | **10a5** | `p10a5` | % | Control time |
| **Control coverage** | **Cov** | `coverage_pct` | % | Control time |

### 10.0 hold

*Calculation.* The part of the covered control time with the aim point in the 10.0 zone, in percent. 100 % means that the aim stayed in the 10.0 zone during all of the control time.

*Values.* Higher is better. The value depends on your hold and on where your hold is on the target. When your sights are not set correctly, the value is low, also with a good hold.

*Use in training.* Use it to see if you held in the ten before the shot. When **10.0 hold** is high but the score is low, the cause is the release, not the hold. Then look at **AAP to shot** and at the release metrics.

### 10a0 hold

*Calculation.* As **10.0 hold**, but the 10.0 zone is around the absolute-ten centre, not around the target centre. The setting **Absolute-ten centre (10a)** selects this centre.

*Values.* Higher is better. The position of your group does not change this value. Thus it shows only how steady you held.

*Use in training.* Compare **10a0 hold** with **10.0 hold**. When **10a0 hold** is high and **10.0 hold** is low, your hold is good, but your group is not at the centre. Then correct the sights or the zero. When both values are low, train your hold.

### 10.5 hold and 10a5 hold

*Calculation.* As **10.0 hold** and **10a0 hold**, but with the 10.5 zone. The 10.5 zone is smaller than the 10.0 zone.

*Values.* Higher is better.

*Use in training.* Use these values when your **10.0 hold** is often near 100 %. They then show differences that **10.0 hold** does not show.

### Control coverage

*Calculation.* The covered time of the control time, in percent of its length.

*Values.* 100 % means that the camera saw the aim during all of the control time. Below 80 %, OOSST marks the shot with low coverage.

*Use in training.* This value is a check of the tracking, not of your shooting. When the coverage is often low, examine the lighting and the camera. See [Troubleshooting](../troubleshooting.md).

## Aim speed and path

Full formulas: [design document, section 1](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#1-conventions) and [section 2](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#2-classic-shot-parameters-shot-table-columns).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **S1 speed** | **S1** | `s1_mm_s` | mm/s | −1000 ms to 0 ms, always |
| **S2 speed** | **S2** | `s2_mm_s` | mm/s | S2 window: −250 ms to 0 ms by default |
| **L path** | **L** | `l_mm` | mm | Control time |
| **L250 path** | **L/250** | `l250_mm` | mm | S2 window |
| **S2 coverage** | **Cov S2** | `s2_coverage_pct` | % | S2 window |

### S1 speed

*Calculation.* The length of the path of the aim point in the last 1000 ms before the shot, divided by the covered time. The window is always 1000 ms. The control time does not change it.

*Values.* Lower is better. A lower value means that the aim moved less. A still aim gives 0 mm/s. For example, an aim that moves on a circle with a radius of 1 mm, one time each second, gives 6.3 mm/s.

*Use in training.* S1 shows how steady you were in the last second. Compare it between sessions, positions and guns. The Live view card **Speed** shows the mean speed over the control time. With the default control time of 1000 ms, **Speed** and **S1** are the same value.

### S2 speed

*Calculation.* As **S1 speed**, but over the S2 window: the last 250 ms before the shot by default (**S2 window (ms)**).

*Values.* Lower is better. When S2 is much higher than S1, the aim moved faster immediately before the shot. This can show a movement at the release.

*Use in training.* Compare S2 with S1. Train a trigger release that does not make S2 higher than S1.

### L path

*Calculation.* The length of the path of the aim point during the control time.

*Values.* Lower is better. With a control time of 1000 ms and full coverage, L in mm has almost the same number as S1 in mm/s.

*Use in training.* Use L to compare holds that have the same control time. When you change the control time, L changes too.

### L250 path

*Calculation.* The length of the path of the aim point in the S2 window (250 ms by default).

*Values.* Lower is better.

*Use in training.* Use it together with **S2 speed**.

### S2 coverage

*Calculation.* The covered time of the S2 window, in percent of its length.

*Values.* 100 % means that the camera saw the aim during all of the S2 window.

*Use in training.* This value is a check of the tracking. When it is low, **S2 speed** and **L250 path** are less reliable.

## Aim point and shot position

Full formulas: [design document, section 2.3](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#23-da) and [section 2.4](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#24-average-aiming-point-aap).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **DA distance** | **DA** | `da_mm` | mm | Shot point |
| **Shot direction** | **D** | `dir_deg` | deg | Shot point |
| **AAP x** | **AAPx** | `aap_x_mm` | mm | Control time |
| **AAP y** | **AAPy** | `aap_y_mm` | mm | Control time |
| **AAP to shot** | **AAPd** | `aap_dev_mm` | mm | Control time and shot point |
| **AAP to centre** | **AAPc** | `aap_off_mm` | mm | Control time |

### DA distance

*Calculation.* By default, the distance from the target centre to the shot point. The setting **DA distance** changes what DA measures:

- **Centre to shot** (default): from the target centre to the shot point.
- **Average aiming point to shot**: from the AAP to the shot point. This is the same value as **AAP to shot**.
- **MPI to shot**: from the MPI of the group of shot kinds to the shot point.

*Values.* Lower is better. With the default option, DA gives the same information as the score, but in mm.

*Use in training.* Use the option **MPI to shot** to see how far each shot is from the centre of your group. Then the sights and the zero have no effect on the value.

### Shot direction

*Calculation.* The direction from the target centre to the shot point, clockwise from 12 o'clock. The Live view shows it as an arrow and as a clock position.

*Values.* There is no good or bad value. The directions of many shots can show a pattern.

*Use in training.* When many low shots have the same direction, find the cause that moves the shot to that side. For example, examine the grip and the movement of the trigger finger.

### AAP x and AAP y

*Calculation.* The horizontal (x) and the vertical (y) position of the AAP.

*Values.* Values near 0 mm mean that you held at the target centre.

*Use in training.* When **AAP x** or **AAP y** is far from 0 on most shots, you hold away from the centre. Examine your sight picture and the zero of the calibration.

### AAP to shot (AAPd)

*Calculation.* The distance from the AAP to the shot point.

*Values.* Lower is better. A small value means that the shot went where you held. A large value means that the aim moved away from your hold at the release. Thus this value shows your trigger control.

*Use in training.* When **AAP to shot** is often large, train the trigger release in dry fire. Keep the aim still during the release. Also look at the release metrics.

### AAP to centre (AAPc)

*Calculation.* The distance from the AAP to the target centre.

*Values.* Lower is better. It shows how accurately you aimed, without the effect of the release.

*Use in training.* Compare **AAP to centre** with **AAP to shot**:

- **AAP to centre** large and **AAP to shot** small: the shot goes where you hold, but you hold away from the centre. Correct your sight picture or the zero.
- **AAP to centre** small and **AAP to shot** large: you aim well, and the cause is the release.

## Hold stability

All these values use the control time and the AAP of the shot. The shot table, History and the coach view show them. The Live view cards show only **Hold radius**. Full formulas: [design document, section 3.1](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#31-hold-stability-over-wc-0-relative-to-the-aap).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **Hold mean radius** | **MR** | `hold_mr_mm` | mm | Control time |
| **Hold SD x** | **SDx** | `hold_sd_x_mm` | mm | Control time |
| **Hold SD y** | **SDy** | `hold_sd_y_mm` | mm | Control time |
| **Hold radius SD** | **SDr** | `hold_sd_mm` | mm | Control time |
| **Hold ellipse area** | **Ell** | `hold_ellipse_area_mm2` | mm² | Control time |
| **Hold ellipse angle** | **EllA** | `hold_ellipse_angle_deg` | deg | Control time |
| **Hold ratio** | **HR** | `hold_ratio_pct` | % | Control time |
| **Sway frequency** | **Hz** | `hold_freq_hz` | Hz | Control time |
| **Settling** | **Set** | `settling` | no unit (a ratio) | −3000 ms to 0 ms, always |

### Hold mean radius

*Calculation.* The mean distance of the aim point from the AAP during the control time. Each aim point counts for the time that the aim stayed there. The Live view card **Hold radius** shows this value.

*Values.* Lower is better. It is the size of your hold area. For example, an aim that moves on a circle with a radius of 1 mm gives 1.0 mm. Compare the value with the ring width of your target.

*Use in training.* Use it to follow the size of your hold from session to session.

### Hold SD x and Hold SD y

*Calculation.* The standard deviation (SD) of the horizontal (x) and of the vertical (y) aim position around the AAP, during the control time.

*Values.* Lower is better. When **Hold SD x** is larger, the aim moves more from side to side. When **Hold SD y** is larger, the aim moves more up and down.

*Use in training.* Use the larger direction to find the cause of the movement, for example in your stance, your grip or your breathing.

### Hold radius SD

*Calculation.* The SD of the distance of the aim point from the AAP, during the control time.

*Values.* Lower is better. A low value with a large **Hold mean radius** shows a regular movement, for example on a circle. A high value shows that the aim sometimes moved far from the AAP.

*Use in training.* Use it together with **Hold mean radius**.

### Hold ellipse area

*Calculation.* OOSST calculates an ellipse from the aim positions of the control time. The ellipse has a size of two SDs in each direction (the 2σ ellipse). Most of the aim positions are in it. The value is the area of this ellipse.

*Values.* Lower is better. The area shows the movement in all directions as one value.

*Use in training.* Compare the area between sessions, positions and guns. Use it together with **Hold ellipse angle**.

### Hold ellipse angle

*Calculation.* The direction of the long axis of the hold ellipse, clockwise from 12 o'clock, from 0 to 180 deg. 0 is a vertical long axis. 90 is a horizontal long axis.

*Values.* There is no good or bad value. The angle shows the main direction of your movement. When the ellipse is almost a circle, the angle has little meaning.

*Use in training.* The same angle on many shots shows a constant direction of movement. Find its cause in your position.

### Hold ratio

*Calculation.* The part of the covered control time with the aim point near the AAP, in percent. "Near" means a distance that is not more than the radius of the 10.0 zone. The value is the same as **10a0 hold** with the option **Average aiming point**.

*Values.* Higher is better. 100 % means that the aim stayed near your mean aim point during all of the control time.

*Use in training.* Train your hold with the mode **Drill: 8 s hold without shooting**. History shows the **Hold ratio** of each hold in **Non-shot episodes**.

### Sway frequency

*Calculation.* The main frequency of the aim movement, from 1 Hz to 20 Hz. With a control time of 1000 ms or more, OOSST finds the strongest frequency of the movement. With a shorter control time, OOSST counts how often the aim crosses its mean position. With fewer than 10 camera samples, there is no value.

*Values.* There is no good or bad value. A low frequency shows a slow sway. A high frequency shows a fast tremor. The camera must take more than two images in each period of the movement. Thus, with a camera at 30 frames per second, values above 15 Hz are not reliable.

*Use in training.* Use the frequency to find the cause of the movement. Compare it when you change your position, your grip or your rest.

### Settling

*Calculation.* OOSST calculates the mean distance of the aim from the AAP in two parts of the trace: from 3000 ms to 1500 ms before the shot, and in the last 1500 ms. **Settling** is the first mean distance divided by the second. The window is always 3000 ms. The control time does not change it. When one of the two parts has no camera samples, there is no value.

*Values.* Above 1, your hold became smaller before the shot. This is good. Below 1, your hold became larger before the shot. Possibly, you held too long. For example, a hold radius of 2 mm and then 1 mm gives 2.0.

*Use in training.* When **Settling** is often below 1, fire earlier, or lower the gun and start again. Compare it with **Aiming time**.

## Release

These values show what the aim did at the moment of the shot. The shot table, History and the coach view show them. The Live view cards do not show them. Full formulas: [design document, section 3.2](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#32-release-analysis).

A sample interval is the time between two camera images that follow each other. With a camera at 60 frames per second, a sample interval is about 17 ms.

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **Release speed** | **Rv** | `rel_v_mm_s` | mm/s | Last 3 sample intervals before the shot |
| **Release acceleration** | **Ra** | `rel_a_mm_s2` | mm/s² | Last 2 sample intervals before the shot |
| **Release direction** | **Rdir** | `rel_dir_deg` | deg | Last sample interval before the shot |
| **Release inward** | **Rin** | `rel_inward` | 1 or 0 | Last sample interval before the shot |
| **Time since reversal** | **Rrev** | `rel_since_reversal_ms` | ms | Control time |
| **Coordination slope** | **Coord** | `coord_slope_mm_s` | mm/s | −200 ms to 0 ms, always |
| **Shift best time** | **ShΔ** | `shift_best_ms` | ms | −1000 ms to +100 ms |
| **Shift best score** | **ShR** | `shift_best_tenths` | points | −1000 ms to +100 ms |
| **Release quality** | **RQ** | `release_quality` | no unit (0 to 100) | Control time |

### Release speed

*Calculation.* The speed of the aim point in the last 3 sample intervals before the shot. OOSST uses the smoothed positions. With a camera at 60 frames per second, this is the last 50 ms.

*Values.* Lower is better. A low value means that the aim was almost still at the release.

*Use in training.* Compare it with **S1 speed**. When the release speed is much higher than S1, the aim moved at the release. Train a trigger release that does not move the gun.

### Release acceleration

*Calculation.* The change of speed between the last two sample intervals before the shot, divided by their mean duration. A positive value means that the aim became faster. A negative value means that the aim became slower.

*Values.* Near 0 is better. A large value, positive or negative, can show a flinch: a sudden movement immediately before the shot.

*Use in training.* When you often see large values, replay these shots and look at the trace immediately before the shot. Train a smooth trigger pull in dry fire.

### Release direction

*Calculation.* The direction of the aim movement in the last sample interval before the shot, clockwise from 12 o'clock. When the aim did not move, there is no value.

*Values.* There is no good or bad value. The same release direction on many shots shows a pattern.

*Use in training.* Compare the release direction with the **Shot direction** of your low shots. When the two directions agree, the movement at the release moved these shots.

### Release inward

*Calculation.* 1 when the aim moved toward the AAP at the shot. 0 when it did not.

*Values.* 1 is better. It means that the aim moved to your hold area at the release. In the averages of **Statistics**, the mean of this value is the part of the shots with an inward movement. For example, 0.7 means 70 % of the shots.

*Use in training.* A low mean shows that you often fire while the aim moves away from the centre of your hold.

### Time since reversal

*Calculation.* The time from the last change of direction of the aim movement to the shot. OOSST examines the horizontal and the vertical movement separately and uses the more recent change. It examines only the control time. When the control time has no change of direction, there is no value.

*Values.* There is no single good value. A short time means that you fired immediately after the aim changed its direction.

*Use in training.* Examine the values for a pattern. When you often fire immediately after a change of direction, you possibly fire when the aim returns to the centre. Then train a release that does not wait for a good moment.

### Coordination slope

*Calculation.* OOSST fits a straight line to the distance of the aim from the target centre in the last 200 ms before the shot. The value is the slope of this line. A positive value means that the aim moved away from the centre. A negative value means that the aim moved toward the centre.

*Values.* Near 0 or below 0 is better. A large positive value means that the aim moved away from the centre at the release. This shows a poor release timing.

*Use in training.* The **Coordination** scope graph shows the mean distance curve of the shots in the scope. It marks the last 0.2 s and shows the mean slope. Train to release while the aim is steady or moves toward the centre.

### Shift best time and Shift best score

*Calculation.* OOSST calculates the score of the aim point at different times near the shot. The times are from 1000 ms before the shot to 100 ms after the shot, in steps of 10 ms. The result is the shift curve. **Shift best time** is the time with the best score. **Shift best score** is that score, for example 10.9. The **Shots (CSV)** export gives it in tenths: 109 is 10.9. When two times have the same score, OOSST uses the time nearer to the shot.

*Values.* A **Shift best time** near 0 ms is good. It means that you fired at the best moment. A negative value means that the aim was better before the shot. When the best score is much higher than your score, and the best time is a little before the shot, your release was late.

*Use in training.* The **Shift** scope graph shows the mean score of the aim point against the time shift. When the curve is higher before 0 ms, train to release without delay when the aim is good.

### Release quality (experimental)

*Calculation.* A value from 0 to 100 from five other values. OOSST starts at 100 and:

- subtracts 6 × **Release speed** / w, not more than 30,
- subtracts 0.2 × **Release acceleration** / w (without its sign), not more than 20,
- subtracts 4 × **AAP to shot** / w, not more than 20,
- adds 5 when **Release inward** is 1,
- subtracts 3 × **Hold mean radius** / w, not more than 15.

Here w is the ring width of the target in mm. The result stays between 0 and 100. **Release quality weights (experimental score)** sets these numbers.

*Values.* Higher is better. A still aim at the shot gives 100. The value is experimental. Use it only to compare your own shots.

*Use in training.* Look at the parts of the value: **Release speed**, **Release acceleration**, **AAP to shot** and **Hold mean radius**. Train the part that subtracts the most points.

## Follow-through

These values show what the aim did after the shot. Full formulas: [design document, section 2.5](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#25-follow-through).

| Name in OOSST | Column | Id | Unit | Window |
|---|---|---|---|---|
| **Follow-through displacement** | **FTd** | `followthrough_mm` | mm | 0 ms to +250 ms, always |
| **Follow-through speed** | **FTv** | `ft_speed_mm_s` | mm/s | Follow-through window: 0 ms to +500 ms by default |
| **Follow-through return** | **FTr** | `ft_return_mm` | mm | +250 ms to the end of the follow-through window |

In live fire, the recoil moves the gun after the shot. Then these values show the recoil more than your follow-through. The recoil can also move the target out of the camera image. Then there is no value. Thus the averages in the statistics leave out the follow-through values of live-fire shots of a cartridge gun (not of an air gun). Compare these values only between shots of the same fire mode.

### Follow-through displacement

*Calculation.* The distance from the shot point to the mean aim point of the first 250 ms after the shot.

*Values.* Lower is better. A small value means that the gun stayed on the shot point immediately after the shot.

*Use in training.* Keep your aim and your trigger finger still after the shot. Look at the follow-through in the replay of the shot.

### Follow-through speed

*Calculation.* The mean speed of the aim point in the follow-through window: 500 ms after the shot by default (**Follow-through window (ms)**).

*Values.* Lower is better. A high value means that the gun moved much after the shot.

*Use in training.* Compare it with **S1 speed**. When the follow-through speed is much higher than S1, you possibly stopped your hold at the shot.

### Follow-through return

*Calculation.* The distance from the AAP to the mean aim point from 250 ms after the shot to the end of the follow-through window. The follow-through window must be longer than 250 ms. Without camera samples in this part, there is no value.

*Values.* Lower is better. A small value means that the aim returned to your hold area after the shot.

*Use in training.* Continue to aim for a short time after the shot, until the aim returns to your hold area.

## Shot group and score

These values describe a group of shots. **Scope** selects the shots: the session, a phase, a series or the ticked shots. **Statistics** shows the values. Full formulas: [design document, section 4](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#4-group-and-session-statistics).

These values are not in the shot table or in the **Shots (CSV)** export. Thus the id column gives the name in the design document.

| Name in OOSST | Id | Unit | How OOSST calculates it | What it tells you |
|---|---|---|---|---|
| **Shots** | `n` | none | The number of shots in the scope. | |
| **Total (decimal / integer)** | `total_tenths`, `total_int` | points | The sum of the decimal scores and the sum of the integer scores. | Your result. |
| **Average (decimal / integer)** | `avg_tenths`, `avg_int` | points | The mean decimal score and the mean integer score. | Use it to compare sessions with different numbers of shots. |
| **Inner tens** | `x_count` | none | The number of inner tens (X). | |
| **Best shot** | `best_tenths` | points | The highest decimal score and the number of its shot. Click it to select the shot. | |
| **Worst shot** | `worst_tenths` | points | The lowest decimal score and the number of its shot. Click it to select the shot. | Look at the trace of this shot to find the error. |
| **Score SD** | `sd_tenths` | points | The SD of the decimal scores. | How constant your scores are. Lower is better. |
| **MPI x / y (mm)** | `mpi_x`, `mpi_y` | mm | The mean position of the shots. | Where your group is. |
| **MPI offset and direction** | `mpi_off`, `mpi_dir` | mm, deg | The distance and the direction of the MPI from the target centre. | A large offset shows that the sights or the zero are not correct, or that your hold is not at the centre. |
| **Extreme spread (mm)** | `es` | mm | The largest distance between the centres of two shots. | The size of the group. One bad shot changes it much. |
| **Mean radius (mm)** | `mr` | mm | The mean distance of the shots from the MPI. | The size of the group. One bad shot changes it less. Lower is better. |
| **R50 (mm)** | `r50` | mm | The median distance of the shots from the MPI: half of the shots are nearer to the MPI. | The size of the group without the effect of a few bad shots. Lower is better. |
| **SD x / y / radial (mm)** | `sd_x`, `sd_y`, `sd_r` | mm | The SD of the x positions and of the y positions. The radial SD is the square root of (SD x² + SD y²). | When SD x is larger, the group is wider than high. |
| **Enclosing circle radius (mm)** | `mec_r` | mm | The radius of the smallest circle that contains the centres of all shots. The target draws this circle larger by the radius of the pellet or bullet. | The size of the group. Lower is better. |
| **Elliptical factor (shots)** | `ef_shots` | none | The width of the group divided by its height. | Above 1, the group is wider than high. Below 1, it is higher than wide. |
| **Elliptical factor (traces)** | `ef_trace` | none | The SD of the horizontal aim movement divided by the SD of the vertical aim movement, over the control times of all shots. | Above 1, you move more from side to side than up and down. |
| **Aim stability (mm)** | `aim_stability` | mm | The extreme spread of the AAPs of the shots. | How much your hold position changes from shot to shot. Lower is better. |
| **Aim accuracy (mm)** | `aim_accuracy` | mm | The distance of the mean AAP from the target centre. | How well you aim at the centre. Lower is better. |
| **Shooting time** | `duration_s` | s | The time from the first shot to the last shot. | |
| **Pace (average time per shot)** | `avg_time_per_shot_s` | s | The shooting time divided by the number of shots minus 1. | Your pace. |
| **Interval stability** | `interval_stability_pct` | % | 100 × (1 − SD of the shot intervals / mean shot interval). The value is not less than 0. | 100 % is a fully constant rhythm. |

History shows all these values in the list below **Scope**. Live and Coach show some of them as tiles with shorter names: **Aim stability** is **Aim stability (mm)**, and **Aim accuracy** is **Aim accuracy (mm)**. The list then has only the other values.

*Use in training.*

- Compare the **Mean radius** of the group with the **Hold mean radius** of the shots. When the group is much larger than the hold, the release moves the shots.
- Compare **Aim accuracy** with the **MPI offset and direction**. Your aim can be near the centre while the MPI is not. Then the release moves the shots to one side, or the zero is not correct.
- When **Aim stability** is large, your hold position changes from shot to shot. Train a constant sight picture and position.

## Holds without a shot

When you aim and do not fire, OOSST can store the hold as a non-shot episode (**Store episodes without a shot**, a setting of the advanced mode). OOSST does not store a hold that is shorter than **Shortest stored episode without a shot (ms)** (default 2000 ms). History shows these holds in **Non-shot episodes**: **Duration**, **Hold radius** (the **Hold mean radius**), **Hold ratio** and **Sway frequency**. The values use the steadiest part of the hold, with the length of the control time. Thus the movement onto the target and off the target does not change them. Full formulas: [design document, section 3.4](https://github.com/KajbaM/oosst/blob/main/docs/design/11-metrics-and-analytics.md#34-non-shot-episodes-holds-without-a-shot).

Use the mode **Drill: 8 s hold without shooting** to train your hold without a shot.

## Selected window in History

In History, drag on a lane under the target to select a time window. The view shows four values for this window:

- **Mean distance**: the mean distance of the aim from the target centre.
- **In 10.0**: the part of the covered time with the aim in the 10.0 zone, in percent.
- **Mean speed**: the path length divided by the covered time.
- **Path length**: the length of the path of the aim.

These values use the same rules for coverage and smoothing as the metrics of the shot. When the window has no camera samples, the view shows **No samples in the window**.

## Related pages

- [Statistics and charts](statistics-and-charts.md)
- [The Live view](live-view.md)
- [History and replay](history-and-replay.md)
- [Glossary](../glossary.md)
