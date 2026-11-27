# Proposal

## Why

`audio.channel_mode` (`max` or `mix`, default `max`) was in the settings schema, but the station opened every input as mono and did not read the key (A10). docs/09 §2 asks for the channel with the higher RMS over the last 2 s, or the mean of the channels.

## What Changes

- Core `audio::channels::ChannelSelector` makes one channel from interleaved frames. `max` takes the channel with the higher RMS over the last 2 s (20 blocks of 0.1 s; the channel changes only at a block end). `mix` takes the mean. It does not allocate.
- The station opens the native input with 2 channels and runs the selector in the audio callback. The mode is read live from the settings.
- The audio status has `input_channels`, `channel_mode` and `selected_channel`. Settings → Microphone shows the channel choice of a stereo input and the "Stereo input" form with the setting.
- The release checklist has a manual stereo microphone check.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-010.

## Impact

Core `audio/channels.rs` (new); station `audio.rs`; web `AudioSettings.tsx`, `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`; `RELEASING.md`; docs/09 §2.
