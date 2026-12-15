# Writing guide for the user guide

This guide is for the people who write the pages in `docs/user/`. The readers are shooters and coaches. Most of them are not technical.

## Language

- Write in ASD-STE100 Simplified Technical English.
- Write to the reader: "you". Use the imperative for steps: "Click **Start**."
- Use one sentence for one instruction. Keep a step to 20 words or fewer.
- Use one term for one thing. Use the words of the glossary (`glossary.md`).
- Do not use developer words. Use the words in the right column:

| Do not write | Write |
|---|---|
| endpoint, API, route | (do not mention) |
| WebSocket, stream, client | connection, browser, tablet |
| session actor, core, WASM | OOSST, the station |
| config, JSON, schema | setting, settings file |
| repo, build, compile | download, install |
| detector, pipeline | tracking |
| latency | delay |

- Do not use the names of commercial products. Use neutral terms: "an electronic trainer", "electronic scoring targets".

## Pages

- One task per task page. Use the template in `_templates/task.md`.
- Concept pages explain one idea. Use `_templates/concept.md`.
- Troubleshooting pages are tables: symptom, cause, fix. Use `_templates/troubleshooting.md`.
- Release notes use `_templates/release-notes.md`.
- Write the UI words exactly as the UI shows them, in **bold**.
- Write a path through the settings with arrows: Settings → **Station** → **Network**.
- Each step has one action. Put the expected result after the step: "The target shows the trace."

## Screenshots

- Capture screenshots from the simulator (`oosst-station --simulate`) at a window width of 1280 px.
- Save them as PNG in `docs/user/images/`, with a name that tells the page and the step: `quick-start-03-new-session.png`.
- Use a screenshot only when it helps to find a control. Do not show personal data.

## Links

- Use relative links: `[Calibration](setup/calibration.md)`.
- The link check of CI fails on a broken link.

## The new-user test

Before a release, a person who has not used OOSST does each task page without help. Write down each place where the person stopped, and fix the page.
