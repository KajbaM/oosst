# Statistics and charts

## Session statistics

The statistics panel of a session shows the totals, the series, the ring counts and the group values (MPI, extreme spread, mean radius, R50). **Metric averages** shows the mean and SD of each metric. **Scope** selects the whole session, a series, a phase or the ticked shots.

In History, **Session info** is the only place with the totals and the group values of the session. It also shows the best shot, the worst shot, the score SD and the pace. Click the best or the worst shot to select it. A wide table scrolls inside its panel.

**Metrics & graphs** selects the metrics of **Selected shot metrics**, of **Metric averages** and of the compare panel. The column button of the shot table selects the columns of the table. Use **Metric preset** to select a set of metrics at once:

- **Aiming**: the aiming time, the hold in the 10.0, 10a0 and 10.5 zones, S1, the path length, the hold radius and spread, the hold ratio and the settling.
- **Shot release**: S2, the path length in the last 250 ms, the follow-through, the release speed, acceleration, direction and inward motion, the coordination slope and the release quality.
- **Scoring**: DA, the AAP distances, the time between shots, the direction of the shot and the best timing shift.

A preset changes only the metrics. The graphs and **Control window** stay. **Reset to default** sets **Control window**, the metrics, the graphs and **Raw diagnostic metrics** to the defaults. The browser keeps your selection.

The [metrics reference](metrics-reference.md) tells what each value means and how you can use it in training.

## Scope graphs

The scope graphs show the mean curves of the shots in the scope: distance from the centre, coordination, shift, speed, the time between shots and the probability of each score.

## Charts

The **Charts** panel has:

- a histogram of the score or of a metric,
- a correlation chart of two metrics (default: aiming time and score) with the regression line, r, p and n,
- the mean score per aiming-time bucket,
- the time between shots against the score.

A correlation needs a minimum number of shots: Settings → **Scoring and display** → **Analysis** → **Minimum shots for a correlation** (default 5). Turn on **Advanced mode** first. See [Simple and advanced mode](settings.md#simple-and-advanced-mode).

## Settings

These settings show only in the advanced mode. See [Simple and advanced mode](settings.md#simple-and-advanced-mode).

Settings → **Scoring and display** → **Scoring and metrics** sets the control time, the aiming zone and the other metric parameters for the next session. It also sets the analysis parameters of these charts. The [metrics reference](metrics-reference.md) lists the metric settings with their defaults.
