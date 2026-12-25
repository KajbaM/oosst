## ADDED Requirements

### Requirement: NFR-MAIN-012 CI installs the browsers with a slow package mirror
CI SHALL install the system packages of a Playwright browser only when the runner image does not have the libraries of that browser. It SHALL keep these packages in a cache, so that a pull request does not depend on the speed of a package mirror.

Priority: S (Should) · Milestone: - · Ref: 19 §2.6

#### Scenario: Chromium and Firefox
- **WHEN** a job installs Chromium or Firefox (`tools/ci/install-browsers.sh`)
- **THEN** it uses no apt package, because the runner image has the libraries (`nfr_main_012_chromium_and_firefox_need_no_package`)

#### Scenario: WebKit on the same runner image
- **WHEN** the cache has the packages of the same runner image and the same Playwright version
- **THEN** the job installs these packages and downloads none (`nfr_main_012_an_equal_runner_image_downloads_no_package`)

#### Scenario: WebKit on a new runner image
- **WHEN** the cache has only the packages of another runner image or another Playwright version
- **THEN** apt downloads only the packages that are not in the cache in the correct version, and `main` saves the new set (`nfr_main_012_a_new_runner_image_uses_the_packages_of_the_older_one`)

#### Scenario: Slow mirror
- **WHEN** a try to install the packages takes more than 8 minutes
- **THEN** the next try keeps the packages that are complete and starts with the next mirror of the runner image, with at most 3 tries (`nfr_main_012_a_failed_try_uses_the_next_mirror`)

#### Scenario: Caches of pull requests
- **WHEN** a job of a pull request ends
- **THEN** it saves no packages (`nfr_main_012_only_main_saves_the_packages`)
