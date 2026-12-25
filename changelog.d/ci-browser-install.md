### Changed

- The checks of a pull request do not depend on the speed of the apt mirror (NFR-MAIN-012). Chromium and Firefox use only the libraries of the runner image, and the packages of WebKit come from a cache.
