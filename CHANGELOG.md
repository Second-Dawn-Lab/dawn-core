# Changelog

## [0.8.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.7.1...v0.8.0) (2026-12-30)


### Features

* add Ukrainian language (translation packs, dictionary, detection, splitter, tone checks) ([dffc442](https://github.com/Second-Dawn-Lab/dawn-core/commit/dffc442598279a710374f4f9d0ad9e840bc1ab79))


### Bug Fixes

* **hotkeys:** keep shortcuts working after a stuck modifier key or a removed keyboard hook, and log it ([dffc442](https://github.com/Second-Dawn-Lab/dawn-core/commit/dffc442598279a710374f4f9d0ad9e840bc1ab79))
* **quality:** check that a polished translation keeps the meaning of the source, without blocking typo fixes ([dffc442](https://github.com/Second-Dawn-Lab/dawn-core/commit/dffc442598279a710374f4f9d0ad9e840bc1ab79))
* **quality:** no "&lt;language&gt;:" label in front of polished text; keep translated "Note:" lines ([dffc442](https://github.com/Second-Dawn-Lab/dawn-core/commit/dffc442598279a710374f4f9d0ad9e840bc1ab79))
* **quality:** reject a translation answered in another language, Latin scripts included ([dffc442](https://github.com/Second-Dawn-Lab/dawn-core/commit/dffc442598279a710374f4f9d0ad9e840bc1ab79))

## [0.7.1](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.7.0...v0.7.1) (2026-11-27)


### Bug Fixes

* recognize captions by their text when they scroll up ([7fb814f](https://github.com/Second-Dawn-Lab/dawn-core/commit/7fb814f2b98a5b6f833b53f1607809609f7ed867))

## [0.7.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.6.0...v0.7.0) (2026-11-18)


### Features

* **hotkeys:** support PrintScreen and navigation keys ([2c30881](https://github.com/Second-Dawn-Lab/dawn-core/commit/2c308817c363c9402a26987fb779192c3a3ef290))

## [0.6.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.5.0...v0.6.0) (2026-11-13)


### Features

* Quality mode, meeting captions and loop-safe translation ([c1ad5c2](https://github.com/Second-Dawn-Lab/dawn-core/commit/c1ad5c22d8b1fc73c743b77e39fb9d659a1b173e))

## [0.5.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.4.0...v0.5.0) (2026-10-31)


### Features

* list windows next to their control, shortcut warnings and double-press check ([5aed895](https://github.com/Second-Dawn-Lab/dawn-core/commit/5aed895ea3616072634ed09fa5f1e58e2854b6e0))
* live captions core, cheap region capture, dictionary packs for 13 languages ([c61bb1d](https://github.com/Second-Dawn-Lab/dawn-core/commit/c61bb1dcae2321a37bb87eda2d5dd440ac1bfbcf))

## [0.4.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.3.0...v0.4.0) (2026-10-31)


### Features

* offline dictionary packs with lemma lookup (dawn-dict) ([53bd673](https://github.com/Second-Dawn-Lab/dawn-core/commit/53bd6737f6b7a4e32db7709ba04af05de4e96817))

## [0.3.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.2.0...v0.3.0) (2026-10-30)


### Features

* editable document segments, save edits with re-open check, drafts ([daa6234](https://github.com/Second-Dawn-Lab/dawn-core/commit/daa62344ed4bfc18b0fc14568210db63dff59f77))

## [0.2.0](https://github.com/Second-Dawn-Lab/dawn-core/compare/v0.1.1...v0.2.0) (2026-10-30)


### Features

* document translation, word alternatives, glossary and better small-text OCR ([beb5a17](https://github.com/Second-Dawn-Lab/dawn-core/commit/beb5a17b304810104f20543f0dd4384fb1c03179))


### Bug Fixes

* apply the glossary to word and sentence alternatives ([e405c9b](https://github.com/Second-Dawn-Lab/dawn-core/commit/e405c9b8c810bf14ca516aa77a8546179d50b3a0))
* glossary over pinned choices, sentence alternatives and term positions ([1c9e9b6](https://github.com/Second-Dawn-Lab/dawn-core/commit/1c9e9b6adceb17bd4101b143bb0be03203c2bd62))
* translate Excel str cells, match Office XML by namespace, whole-word alternatives ([a0b514a](https://github.com/Second-Dawn-Lab/dawn-core/commit/a0b514a8a2d845b696a2c7bfb9bb472a2e941a27))
