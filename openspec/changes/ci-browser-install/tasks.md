## 1. Installation of the browsers

- [x] 1.1 Install Chromium and Firefox without apt packages
- [x] 1.2 Keep the packages of WebKit in a cache that only `main` saves
- [x] 1.3 Start the next try with the next apt mirror
- [x] 1.4 Test the script with stub commands, and in an Ubuntu 22.04 container
- [x] 1.5 Put the packages of the cache into the archive folder of apt before the installation. Job 160199496358 (2026-12-25) had the cache and still downloaded 84 MB of 159 MB: apt prefers its mirror to a named local file of the same version

## 2. Result in CI

- [ ] 2.1 Look at the first run of `main` and the next pull request after the merge: `main` saves the packages, and the pull request downloads none
