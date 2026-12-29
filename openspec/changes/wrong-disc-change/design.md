# Design: wrong-disc-change

## D1. Only when the aim is far from the disc

The risk of such a change is a tracker that leaves the target while the shooter aims. So the distance between the aim point and the present disc decides if a search is permitted. The outer scoring ring is at 1.5 to 2.6 radii of the black disc for the supported targets. The limit is 3 radii.

The aim point is the place of the target centre for an aim at the centre, from the calibration. Without a calibration it is the centre of the image. A camera that does not look along the barrel can then have its target more than 3 radii from the centre of the image. The searches then continue, but a change still needs a disc that is nearer to the aim point.

## D2. Which disc

The nearest disc to the aim point wins, not the one with the best look. Two targets in a range look the same, and the shooter aims at the own one. The factor of 0.8 for the look prevents a change to a weak shadow. When the search does not find the present disc, only the first result counts.

The discs do not move against each other when the gun moves. So the two searches compare the position relative to the present disc.

## D3. The trace breaks by samples

The aiming state is a function of the stored samples (docs/08 §7), so a replay gives the same episodes. The change thus uses no new flag: the rejected samples make a gap that is longer than the gap break, and the next valid sample starts a new part of the trace.

## D4. Time

One search needs 1 to 6 ms on the development computer, every 250 ms, and only while the aim is far from the present disc. The frame queue holds this. The time on a Raspberry Pi 4 is not measured.

## D5. Limits

- An object within 3 radii of the aim point keeps the tracker. The target is then also near it, or the shooter does not aim at the target.
- All tests use synthetic images.
