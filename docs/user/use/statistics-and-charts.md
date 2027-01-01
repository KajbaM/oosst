# Statistics and charts

## Session statistics

The **Statistics** panel of a session shows the totals, the series, the ring counts and the group values (MPI, extreme spread, mean radius, R50). **Scope** selects the shots: the result, the whole session, a series, a phase or the ticked shots.

A 25 m pistol match has two targets. The group and aim values then use only the shots on one target, and a text above the values tells you which one. To see the values of the other target, select its phase in **Scope**. The end summary shows the values of each target. **Compare** and the mean radius in **Progress** use the last target.

The table with the columns **Metric**, **Mean ± SD**, **Min to max** and **n** shows the averages of all metrics. Here n is the number of shots with a value.

In History, the list below **Scope** shows the totals and the group values. It also shows the best shot, the worst shot, the score SD and the pace. Click the best or the worst shot to select it. A wide table scrolls inside its panel.

In History, **Metrics & graphs** selects the metrics that show for the selected shot, in the compare panel, and as columns of the series table and the phase table. The column button of the shot table selects the columns of that table. Use **Metric preset** to select a set of metrics at once:

- **Aiming**: the aiming time, the hold in the 10.0, 10a0 and 10.5 zones, S1, the path length, the hold radius and spread, the hold ratio and the settling.
- **Shot release**: S2, the path length in the last 250 ms, the follow-through, the release speed, acceleration, direction and inward motion, the coordination slope and the release quality.
- **Scoring**: DA, the AAP distances, the time between shots, the direction of the shot and the best timing shift.

A preset changes only the metrics. The graphs and **Control window** stay. **Reset to default** sets **Control window**, the metrics, the graphs and **Raw diagnostic metrics** to the defaults. The browser keeps your selection.

The [metrics reference](metrics-reference.md) tells what each value means and how you can use it in training.

## Scope graphs

The **Scope graphs** panel in History uses the shots of **Scope**. Select a tab:

| Tab | What it shows |
|---|---|
| **Distance** | The mean distance from the target centre, and the mean horizontal and vertical position, before and after the shot. |
| **Coordination** | The mean distance from the target centre, with the last 0.2 s marked. |
| **Shift** | The mean score if you had fired earlier or later. |
| **Speed** | The mean speed of the aim. |
| **Intervals** | The score of each shot at its time in the session. |
| **Probability** | The expected total, and how often you can expect each ring. |

**Model** shows the curves of a different session in the first four tabs. Use it to compare a session with your best session.

A curve stops where fewer than half of the shots have a value. The curves use at most the first 200 shots.

## Charts

The **Charts** panel in History also uses the shots of **Scope**. **Chart** selects one of these charts:

- **Correlation**: two metrics against each other (default: aiming time and score) with the regression line, r, p and n.
- **Histogram**: how often each value of the score or of a metric occurs.
- **Score by aiming time**: the mean score for each range of aiming times.
- **Time between shots**: the time between shots against the score.

A correlation needs a minimum number of shots: Settings → **Scoring and display** → **Analysis** → **Minimum shots for a correlation** (default 5). Turn on **Advanced mode** first. See [Simple and advanced mode](settings.md#simple-and-advanced-mode).

## Settings

These settings show only in the advanced mode. See [Simple and advanced mode](settings.md#simple-and-advanced-mode).

Settings → **Scoring and display** → **Scoring and metrics** sets the control time, the aiming zone and the other metric parameters for the next session. It also sets the analysis parameters of these charts. The [metrics reference](metrics-reference.md) lists the metric settings with their defaults.
