## Why

On 2026-12-25 the required check `test (ubuntu-22.04)` of pull request #435 failed, although no test failed (job 159776268549). The step that installs the Playwright browsers ran `playwright install --with-deps`. It had to download 161 MB of apt packages, and the apt mirror gave about 150 kB/s. Three tries of 8 minutes each were not sufficient: 21.8 MB were missing at the start of the last try. On 2026-12-04 the same mirror gave no data for 34 minutes (run 47230157630).

The log of this job shows which packages the runner image does not have:

| Browser | Packages that Playwright names | Not in the runner image |
|---|---|---|
| Chromium | 22 libraries | none |
| Firefox | 27 packages | `ffmpeg`, for videos |
| WebKit | 57 packages | 22 packages, for example `libgtk-4-1` and `gstreamer1.0-libav` |
| Each browser | 12 packages for fonts and the display | 7 font packages |

So only WebKit needs the mirror.

## What Changes

- `tools/ci/install-browsers.sh` installs Chromium and Firefox without an apt package. The missing packages are fonts, which the same suite on Windows also does not have, and `ffmpeg`. No page and no test plays a video.
- The job `e2e (ubuntu-22.04, viewing)` keeps the packages of WebKit in a cache. With the same runner image and the same Playwright version, it installs them and downloads nothing.
- With another runner image or Playwright version, apt uses each package of the cache that has the correct version, and downloads only the others.
- After a failed try, the next try starts with the next apt mirror of the runner image. apt itself changes the mirror only when a mirror does not answer, not when it is slow.
- Only `main` saves the packages, as the build caches. One cache has about 160 MB.

Measured in an Ubuntu 22.04 container without other packages, where WebKit needs 354 packages:

| Cache | Download of packages | Download of package lists |
|---|---|---|
| None | 188 MB | 50.5 MB |
| Packages without an equal cache key (all versions were correct) | 0 MB | 50.5 MB |
| Packages with an equal cache key | 0 MB | 0 MB (the container had no network) |

A test with a first mirror that gives 1 kB each second for each file: the first try stopped at its time limit (40 s in this test), and the second try got the packages from the next mirror. The installation took 84 s.

WebKit started and showed a page in each case. In 18 examined jobs, the installation of all browsers took 40 to 177 s (median 56 s). No run in CI exists yet.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-maintainability`: NFR-MAIN-012, the installation of the browsers in CI.

## Impact

- `.github/workflows/ci.yml`, `tools/ci/install-browsers.sh`, `xtask/src/browser_install.rs` (tests of the script). No change of the product.
- No browser and no test is removed.
