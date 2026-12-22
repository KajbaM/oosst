# Design: robust-detection

## Decisions

1. **A free fit first.** With `d2.fixed_radius = auto` and a locked scale, D2 makes a free fit. A valid fit with a coverage of at least 0.75 is the result. Below that coverage a free radius is not certain, so D2 holds the locked radius, as before. A full disc needs one fit, as before. A partial disc needs two.
2. **Shape allowance of 5 % of the radius.** An ellipse at the angle α has a radius difference of ± (1 − cos α)/2 from its mean circle: 0.8 % at 10° and 3 % at 20°. An allowance of 1.5 % gave an error of 1.6 px at 15°, and 3 % gave 3.1 px at 20°, because RANSAC found a circle on one part of the edge. 5 % is correct up to 20°. The nearest ring line is 15 % from the edge.
3. **Cross-check with D1.** Above 20° the same error comes back (up to 13 px at 30°). The weighted centre of a full D1 blob is correct on an ellipse. The cascade therefore keeps D1 when D2 is less confident and moves the centre by more than max(1 px, 0.01·r).
4. **The cut to half confidence stays** when D2 is not valid. With decisions 1 to 3, D2 fails on a real disc only in a very bad image, so a failure is evidence again.
5. **Defaults.** `gate.radius_pct` 20 accepts the distance change of a short home range. `gate.jump_pct` applies alone when the scale is not locked; the spike filter still rejects a one-frame jump.

## False detections

20 frames of the owner's camera without a target ran through the old and the new cascade, with Otsu and adaptive thresholds, without a lock and with locked radii of 50, 66.8 and 169.5 px. No frame passed the gates in both versions. The frames are not in the repository.

## Risks

- A disc-like object with a radius up to 20 % from the locked radius now passes the radius gate. The selection score still prefers the predicted position and the expected size.
- Tests use synthetic images. A test at a real range is still necessary.
