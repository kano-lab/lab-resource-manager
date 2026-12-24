# Changelog

## [3.5.0](https://github.com/kano-lab/lab-resource-manager/compare/v3.4.1...v3.5.0) - 2026-12-24

### Added

- show /free availability as a timeline picture ([#282](https://github.com/kano-lab/lab-resource-manager/pull/282))

### Fixed

- search for exactly the GPUs asked for in the find-availability screen ([#280](https://github.com/kano-lab/lab-resource-manager/pull/280))

## [3.4.1](https://github.com/kano-lab/lab-resource-manager/compare/v3.4.0...v3.4.1) - 2026-12-20

### Fixed

- do not send empty button values in the find-availability screen ([#277](https://github.com/kano-lab/lab-resource-manager/pull/277))

## [3.4.0](https://github.com/kano-lab/lab-resource-manager/compare/v3.3.0...v3.4.0) - 2026-12-20

### Added

- let MCP clients find reservation candidates like the Slack screen ([#275](https://github.com/kano-lab/lab-resource-manager/pull/275))
- rebuild the reservation screens after the second review ([#274](https://github.com/kano-lab/lab-resource-manager/pull/274))
- give rooms a capacity and find rooms for a number of people ([#272](https://github.com/kano-lab/lab-resource-manager/pull/272))
- keep both parts when a yieldable reservation is overlapped in the middle ([#271](https://github.com/kano-lab/lab-resource-manager/pull/271))
- prefer NVLink by default and say who yields what ([#270](https://github.com/kano-lab/lab-resource-manager/pull/270))

### Other

- check every reservation screen against Block Kit limits ([#276](https://github.com/kano-lab/lab-resource-manager/pull/276))

## [3.3.0](https://github.com/kano-lab/lab-resource-manager/compare/v3.2.1...v3.3.0) - 2026-12-20

### Added

- open the find-availability modal from /free and suggest DM lengths ([#259](https://github.com/kano-lab/lab-resource-manager/pull/259))
- edit on the confirmation and offer alternatives when beaten to it ([#258](https://github.com/kano-lab/lab-resource-manager/pull/258))
- suggest reservation lengths from recent reservations ([#257](https://github.com/kano-lab/lab-resource-manager/pull/257))
- open a find-availability modal from /reserve ([#255](https://github.com/kano-lab/lab-resource-manager/pull/255))
- take the overlapped time from a yieldable reservation ([#254](https://github.com/kano-lab/lab-resource-manager/pull/254))
- let a reservation say whether others may book over it ([#253](https://github.com/kano-lab/lab-resource-manager/pull/253))
- keep the requirement a reservation was made for ([#251](https://github.com/kano-lab/lab-resource-manager/pull/251))
- describe GPU memory and NVLink groups in the resource configuration ([#250](https://github.com/kano-lab/lab-resource-manager/pull/250))
- answer availability questions from an in-memory copy of the calendar ([#240](https://github.com/kano-lab/lab-resource-manager/pull/240))
- show how quickly the bot answers Slack in /lrm-status ([#238](https://github.com/kano-lab/lab-resource-manager/pull/238))
- find reservation candidates for a requirement ([#252](https://github.com/kano-lab/lab-resource-manager/pull/252))

### Fixed

- say キャンセル for cancelling, and 今すぐ返却 on the end-now button ([#261](https://github.com/kano-lab/lab-resource-manager/pull/261))
- answer unregistered users' button presses; offer /free's reserve only for GPUs ([#248](https://github.com/kano-lab/lab-resource-manager/pull/248))
- announce an early end under its own heading; drop cancel from the idle DM ([#247](https://github.com/kano-lab/lab-resource-manager/pull/247))
- say when a post-hoc reservation starts, and report acceptance once ([#246](https://github.com/kano-lab/lab-resource-manager/pull/246))
- show what was reserved in the result of creating or changing a reservation ([#245](https://github.com/kano-lab/lab-resource-manager/pull/245))
- continue to the reservation form after registering from /reserve ([#244](https://github.com/kano-lab/lab-resource-manager/pull/244))
- confirm cancellation and settle the channel notification afterwards ([#243](https://github.com/kano-lab/lab-resource-manager/pull/243))
- open the edit form with the current reservation ([#242](https://github.com/kano-lab/lab-resource-manager/pull/242))
- always answer a submitted form and show input errors on the form ([#241](https://github.com/kano-lab/lab-resource-manager/pull/241))

### Other

- remove the old reservation form ([#260](https://github.com/kano-lab/lab-resource-manager/pull/260))
- guard the speed of finding and drawing candidates ([#256](https://github.com/kano-lab/lab-resource-manager/pull/256))

## [3.2.1](https://github.com/kano-lab/lab-resource-manager/compare/v3.2.0...v3.2.1) - 2026-12-19

### Fixed

- use the aws-lc-rs crypto provider instead of ring's ([#213](https://github.com/kano-lab/lab-resource-manager/pull/213))

## [3.2.0](https://github.com/kano-lab/lab-resource-manager/compare/v3.1.1...v3.2.0) - 2026-12-12

### Added

- run without the Slack bot when its tokens are not set ([#200](https://github.com/kano-lab/lab-resource-manager/pull/200))

### Fixed

- check requested resources against a catalog in the core library ([#202](https://github.com/kano-lab/lab-resource-manager/pull/202))
- shut down gracefully on SIGTERM ([#201](https://github.com/kano-lab/lab-resource-manager/pull/201))

### Other

- start jobs and entry points from a composition root ([#199](https://github.com/kano-lab/lab-resource-manager/pull/199))
- split out lab-resource-manager-core and version it apart ([#198](https://github.com/kano-lab/lab-resource-manager/pull/198))

## [3.1.1](https://github.com/kano-lab/lab-resource-manager/compare/v3.1.0...v3.1.1) (2026-11-15)


### Bug Fixes

* stop /free from timing out on a slow Calendar API ([#196](https://github.com/kano-lab/lab-resource-manager/issues/196)) ([a564e3a](https://github.com/kano-lab/lab-resource-manager/commit/a564e3abfba4f2a3ebb219f0e52ae31df2b7cec3))

## [3.1.0](https://github.com/kano-lab/lab-resource-manager/compare/v3.0.0...v3.1.0) (2026-11-13)


### Features

* apply minor and patch releases automatically with a systemd timer ([#194](https://github.com/kano-lab/lab-resource-manager/issues/194)) ([14ea2f0](https://github.com/kano-lab/lab-resource-manager/commit/14ea2f0360ca1889d5cc331fd3ffb738837e3b6f))


### Bug Fixes

* a reservation announcement that did not reach a destination (for example when Slack fails) is sent again to that destination on the next pass, for up to an hour, without repeating it to the others ([#193](https://github.com/kano-lab/lab-resource-manager/issues/193)) ([d3fa2be](https://github.com/kano-lab/lab-resource-manager/commit/d3fa2be78f50c429658fb510beea24443c4b2449))
* an event ID that is already taken is reported as a conflict, as the in-memory repository does, instead of as a connection error ([#193](https://github.com/kano-lab/lab-resource-manager/issues/193)) ([d3fa2be](https://github.com/kano-lab/lab-resource-manager/commit/d3fa2be78f50c429658fb510beea24443c4b2449))
* two reservations of the same GPU conflict even when the GPU's model is written differently ([#193](https://github.com/kano-lab/lab-resource-manager/issues/193)) ([d3fa2be](https://github.com/kano-lab/lab-resource-manager/commit/d3fa2be78f50c429658fb510beea24443c4b2449))

## [3.0.0](https://github.com/kano-lab/lab-resource-manager/compare/v2.0.1...v3.0.0) (2026-11-13)


### ⚠ BREAKING CHANGES

* MCP tools, log fields and the library API now speak of reservations and reserved slots ([#173](https://github.com/kano-lab/lab-resource-manager/issues/173), [#174](https://github.com/kano-lab/lab-resource-manager/issues/174)). See the [migration guide](https://github.com/kano-lab/lab-resource-manager/blob/main/docs/MIGRATION.md).
    - MCP tools that act on one reserved slot are renamed: `list_all_reservations` → `list_reserved_slots`, `list_my_reservations` → `list_my_reserved_slots`, `get_reservation` → `get_reserved_slot`, `update_reservation` → `update_reserved_slot`, `release_reservation_early` → `end_reserved_slot_early`, `cancel_reservation` → `cancel_reserved_slot`. In their output, `owner_email` is now `holder_email`.
    - MCP `get_reservation` and `cancel_reservation` now act on a whole reservation and take its ID: `cancel_reservation` on a recurring reservation cancels every slot.
    - Log fields: `usage_id` → `reserved_slot_id` or `reservation_id`, `owner` → `holder`, `reservations_in_progress` → `reserved_slots_in_progress`, `matched_to_a_reservation` → `matched_to_a_reserved_slot`, and the line `idle reservation pass finished` → `idle reserved slot pass finished`.
    - Library API: rebuilt around reservations and reserved slots; `ResourceUsage` and the use cases built on it are gone.

### Features

* a recurring reservation made in the calendar is announced once when it is created, changed or cancelled, instead of once for every slot, and a change to one of its slots is announced on its own ([#174](https://github.com/kano-lab/lab-resource-manager/issues/174)) ([37cffdc](https://github.com/kano-lab/lab-resource-manager/commit/37cffdcf986715c67afb2a8ff0ae961956418a7d))
* MCP `get_reservation` and `cancel_reservation` act on a whole reservation, and reserved slots say which reservation they belong to and whether it is recurring ([#174](https://github.com/kano-lab/lab-resource-manager/issues/174)) ([37cffdc](https://github.com/kano-lab/lab-resource-manager/commit/37cffdcf986715c67afb2a8ff0ae961956418a7d))
* MCP clients can list what can be reserved (`list_resources`) and see when it is free (`check_availability`) ([#170](https://github.com/kano-lab/lab-resource-manager/issues/170)) ([a24d11c](https://github.com/kano-lab/lab-resource-manager/commit/a24d11c042292b1094681ba510958ac30b4578ac))


### Bug Fixes

* a reservation moved more than 60 days ahead is no longer announced as cancelled, nor as new when it comes back ([#173](https://github.com/kano-lab/lab-resource-manager/issues/173), [#190](https://github.com/kano-lab/lab-resource-manager/issues/190)) ([e2e1e29](https://github.com/kano-lab/lab-resource-manager/commit/e2e1e298e7f63fd3a3771a040d337eef7a6877aa))
* an edit made in the calendar after the app read a reservation is no longer overwritten, and a reservation deleted in the meantime is not recreated ([#173](https://github.com/kano-lab/lab-resource-manager/issues/173)) ([7a15365](https://github.com/kano-lab/lab-resource-manager/commit/7a15365d7f3d7298e0a6da95c83192da329b9d74))
* read calendars shared with the service account again (broken in 2.0.1; the same fix is in 2.0.2) ([#188](https://github.com/kano-lab/lab-resource-manager/issues/188)) ([a58517d](https://github.com/kano-lab/lab-resource-manager/commit/a58517d8631e1aee9f068f4865ea15bae59b401c))

## [2.0.1](https://github.com/kano-lab/lab-resource-manager/compare/v2.0.0...v2.0.1) (2026-11-12)


### Bug Fixes

* announce a reservation ended early as an update, not a deletion ([#169](https://github.com/kano-lab/lab-resource-manager/issues/169)) ([ebe0855](https://github.com/kano-lab/lab-resource-manager/commit/ebe08558106a2a44e450b59213ee62f2446e27d7))
* **deps:** bump axum-server from 0.8.0 to 0.9.0 ([#180](https://github.com/kano-lab/lab-resource-manager/issues/180)) ([f776a1a](https://github.com/kano-lab/lab-resource-manager/commit/f776a1a42a9b3638e06153e0f646c849ddfb755d))
* **deps:** bump google-calendar3 from 6.0.0 to 7.0.0 ([#183](https://github.com/kano-lab/lab-resource-manager/issues/183)) ([29af71c](https://github.com/kano-lab/lab-resource-manager/commit/29af71c84330602eaf6c7b5a29f94d60ff04ba2a))
* **deps:** bump rmcp from 2.2.0 to 3.9.0 ([#184](https://github.com/kano-lab/lab-resource-manager/issues/184)) ([1c3d8fe](https://github.com/kano-lab/lab-resource-manager/commit/1c3d8feb51c5713610efaa34f1a6a26e8efbc26f))
* **deps:** bump toml from 0.9.12+spec-1.1.0 to 1.2.1+spec-1.1.0 ([#182](https://github.com/kano-lab/lab-resource-manager/issues/182)) ([7032279](https://github.com/kano-lab/lab-resource-manager/commit/7032279f97b7d131381834be3e2546f6a6426b32))
* **deps:** update dependencies to pick up security fixes, and audit them in CI ([#177](https://github.com/kano-lab/lab-resource-manager/issues/177)) ([d0a607c](https://github.com/kano-lab/lab-resource-manager/commit/d0a607c302f6c968c341d78b82a86607330901a8))

## [2.0.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.8.0...v2.0.0) (2026-09-21)


### ⚠ BREAKING CHANGES

* google_calendar_mappings.json is no longer read and the GOOGLE_CALENDAR_MAPPINGS_FILE environment variable is gone (both are ignored if left in place; reservation ids copied from pre-v1.5.1 event descriptions stop resolving). In the library API, GoogleCalendarUsageRepository::new no longer takes the mappings path.
* existing resources.toml files stop loading until calendar_id entries are moved into the [storage] section (see the migration guide). In the library API, load_config returns a (ResourceConfig, StorageConfig) pair, ServerConfig and RoomConfig lose their calendar_id field, and GoogleCalendarUsageRepository::new takes the StorageConfig.
* TemplateConfig gains a conflict_item field, so struct-literal construction outside this crate needs updating.
* DetectIdleReservationsUseCase loses its IdentityLinkRepository type parameter and constructor argument; judge_reservation_activity drops its owner_identities parameter; GpuUsageReport gains a required unattributed field; NotificationError gains a RecipientUnknown variant; public error enums are non_exhaustive, so external matches need a wildcard arm.

### Features

* improve how multiple reservation conflicts are presented ([#164](https://github.com/kano-lab/lab-resource-manager/issues/164)) ([bbfb86b](https://github.com/kano-lab/lab-resource-manager/commit/bbfb86b71a52e3fdeab42de2ab2594ae0cfca2d2))
* judge idle reservations by the reserved device, not process identity ([#161](https://github.com/kano-lab/lab-resource-manager/issues/161)) ([6141e74](https://github.com/kano-lab/lab-resource-manager/commit/6141e7454589c8cf70d6f6890fec917b3c56a83b))


### Code Refactoring

* drop the id-mapping file for calendar events ([#166](https://github.com/kano-lab/lab-resource-manager/issues/166)) ([88570ee](https://github.com/kano-lab/lab-resource-manager/commit/88570eeb70cf9f66ef6324265edf15c70a529069))
* separate the storage mapping from resource definitions ([#165](https://github.com/kano-lab/lab-resource-manager/issues/165)) ([cbc3fdc](https://github.com/kano-lab/lab-resource-manager/commit/cbc3fdc482cc6f6519325cd14be470a2fec707c4))

## [1.8.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.7.1...v1.8.0) (2026-08-02)


### Features

* notice a GPU that is held without computing, not just an untouched one ([#157](https://github.com/kano-lab/lab-resource-manager/issues/157)) ([d2dff03](https://github.com/kano-lab/lab-resource-manager/commit/d2dff037291d7d12ab74bc297a920d67c95a5341))

## [1.7.1](https://github.com/kano-lab/lab-resource-manager/compare/v1.7.0...v1.7.1) (2026-08-02)


### Bug Fixes

* rename /status, which Slack will not let an app register ([#155](https://github.com/kano-lab/lab-resource-manager/issues/155)) ([49e9b62](https://github.com/kano-lab/lab-resource-manager/commit/49e9b620da536421659e0c8bc2ec3624f8f30ce6))

## [1.7.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.6.2...v1.7.0) (2026-08-02)


### Features

* ask the owner what to do with a reservation nobody is using ([#138](https://github.com/kano-lab/lab-resource-manager/issues/138)) ([c2d28d3](https://github.com/kano-lab/lab-resource-manager/commit/c2d28d3d126ae9c7eaa7c7347f26e03abe035a0e))
* end a running reservation now instead of deleting it ([#134](https://github.com/kano-lab/lab-resource-manager/issues/134)) ([9f8d431](https://github.com/kano-lab/lab-resource-manager/commit/9f8d431a0f9500c785709b6c60f5eadaea56dc13))
* generate the Slack app manifest from the code ([#154](https://github.com/kano-lab/lab-resource-manager/issues/154)) ([6c793e0](https://github.com/kano-lab/lab-resource-manager/commit/6c793e093bc7d38142a56512da1f5792d8a8cbce))
* let people end a reservation from Slack and MCP ([#135](https://github.com/kano-lab/lab-resource-manager/issues/135)) ([37df3f4](https://github.com/kano-lab/lab-resource-manager/commit/37df3f4118cc3387df3b387a796af978fec1256c))
* look ahead to another day, and reserve from what is free ([#152](https://github.com/kano-lab/lab-resource-manager/issues/152)) ([43da699](https://github.com/kano-lab/lab-resource-manager/commit/43da69960dacdaeffde8e3d946b2e48061912b18))
* notice when a reservation is going unused ([#137](https://github.com/kano-lab/lab-resource-manager/issues/137)) ([7409e8e](https://github.com/kano-lab/lab-resource-manager/commit/7409e8e8371b52679f622e3142e2f9707cc11c68))
* open the reservation modal with devices already chosen ([#151](https://github.com/kano-lab/lab-resource-manager/issues/151)) ([dad4f7c](https://github.com/kano-lab/lab-resource-manager/commit/dad4f7c62fffcd86c54271d8bf80737abbfbb3a0))
* report from Slack whether monitoring is working ([#153](https://github.com/kano-lab/lab-resource-manager/issues/153)) ([4a36888](https://github.com/kano-lab/lab-resource-manager/commit/4a368888cc4b531d250e3a2cf27ed663451dcba6))
* say why a server's usage cannot be observed ([#150](https://github.com/kano-lab/lab-resource-manager/issues/150)) ([e7d6c4e](https://github.com/kano-lab/lab-resource-manager/commit/e7d6c4e427693d2509d18c8058d5df9d9cf6852c))
* show what is free right now from Slack ([#142](https://github.com/kano-lab/lab-resource-manager/issues/142)) ([860e684](https://github.com/kano-lab/lab-resource-manager/commit/860e6845cd25f0417eff1908b0c6824115431afb))
* work out when each resource is free ([#141](https://github.com/kano-lab/lab-resource-manager/issues/141)) ([e7464df](https://github.com/kano-lab/lab-resource-manager/commit/e7464dfeb6f7a8d23fa084ca2d6ea0c5acad7744))


### Bug Fixes

* forget the anti-spam records once they can no longer apply ([#147](https://github.com/kano-lab/lab-resource-manager/issues/147)) ([9b7a2a0](https://github.com/kano-lab/lab-resource-manager/commit/9b7a2a088fe89983f6d9d1bd93157b0f5b768a1c))
* tell cancel failures apart by type instead of by message text ([#145](https://github.com/kano-lab/lab-resource-manager/issues/145)) ([9965545](https://github.com/kano-lab/lab-resource-manager/commit/9965545b9dbdb63facf46498c677db4dfc8cb366))

## [1.6.2](https://github.com/kano-lab/lab-resource-manager/compare/v1.6.1...v1.6.2) (2026-07-28)


### Bug Fixes

* replace the proposal blocks so the buttons actually disappear ([#132](https://github.com/kano-lab/lab-resource-manager/issues/132)) ([3cc6a9b](https://github.com/kano-lab/lab-resource-manager/commit/3cc6a9ba492f7123e2c1cc44149eebf2ff02c06a))

## [1.6.1](https://github.com/kano-lab/lab-resource-manager/compare/v1.6.0...v1.6.1) (2026-07-28)


### Bug Fixes

* convert the log messages that [#121](https://github.com/kano-lab/lab-resource-manager/issues/121) left behind ([#130](https://github.com/kano-lab/lab-resource-manager/issues/130)) ([487187b](https://github.com/kano-lab/lab-resource-manager/commit/487187b3e39bc326cff1ef4c19ca9e77ab561f96))

## [1.6.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.5.3...v1.6.0) (2026-07-28)


### Features

* make operations traceable through structured logs ([#121](https://github.com/kano-lab/lab-resource-manager/issues/121)) ([2ae3321](https://github.com/kano-lab/lab-resource-manager/commit/2ae332116ff9f1eef731a9293f90a0a2fae9aa24))
* record the Slack identifier of every message sent ([#127](https://github.com/kano-lab/lab-resource-manager/issues/127)) ([b5d53df](https://github.com/kano-lab/lab-resource-manager/commit/b5d53dfc1a56cb716b6a9a0c9b673a2b0ffa32c2))


### Bug Fixes

* list resources one per line in the proposal DM ([#124](https://github.com/kano-lab/lab-resource-manager/issues/124)) ([fba281c](https://github.com/kano-lab/lab-resource-manager/commit/fba281c77e13a3e853159fdf287618751be4b3a6))
* name the conflicting reservation's owner when acceptance fails ([#129](https://github.com/kano-lab/lab-resource-manager/issues/129)) ([0b332f3](https://github.com/kano-lab/lab-resource-manager/commit/0b332f387b253b4c74b972cb5db42dfacc0abca0))
* report conflicts per reservation instead of per resource ([#125](https://github.com/kano-lab/lab-resource-manager/issues/125)) ([d36a22d](https://github.com/kano-lab/lab-resource-manager/commit/d36a22db95742609383031760c96e94f5eb9f7e8))
* send one unauthorized-usage notice per reservation ([#123](https://github.com/kano-lab/lab-resource-manager/issues/123)) ([e8bd325](https://github.com/kano-lab/lab-resource-manager/commit/e8bd3255979b91473bb8662a52ea677faac22a6a))
* start a post-hoc reservation when the proposal is accepted ([#128](https://github.com/kano-lab/lab-resource-manager/issues/128)) ([a5bd0fd](https://github.com/kano-lab/lab-resource-manager/commit/a5bd0fd42c096336b91ebc9c772ee449ffbc016f))

## [1.5.3](https://github.com/kano-lab/lab-resource-manager/compare/v1.5.2...v1.5.3) (2026-07-28)


### Bug Fixes

* bound the range of reservations each caller asks for ([#120](https://github.com/kano-lab/lab-resource-manager/issues/120)) ([70023d1](https://github.com/kano-lab/lab-resource-manager/commit/70023d1b068acaf139e82ce8316ab7d7b1b1efd1))


### Reverts

* "refactor: let callers state the range of reservations they need" ([#118](https://github.com/kano-lab/lab-resource-manager/issues/118)) ([38b4258](https://github.com/kano-lab/lab-resource-manager/commit/38b42589070e8fad0f6ec885f9edcf59a9efaf6d))

## [1.5.2](https://github.com/kano-lab/lab-resource-manager/compare/v1.5.1...v1.5.2) (2026-07-28)


### Bug Fixes

* bound how far ahead future reservations are searched ([#115](https://github.com/kano-lab/lab-resource-manager/issues/115)) ([121d7bb](https://github.com/kano-lab/lab-resource-manager/commit/121d7bbbdcb431361194a5ee7b0b629dfc64f6e2))

## [1.5.1](https://github.com/kano-lab/lab-resource-manager/compare/v1.5.0...v1.5.1) (2026-07-28)


### Bug Fixes

* decide identity equality by system and user id only ([#110](https://github.com/kano-lab/lab-resource-manager/issues/110)) ([bfa2fcc](https://github.com/kano-lab/lab-resource-manager/commit/bfa2fcc9403078bf9f7da4ed709b007ea14fd8be))
* serialize acceptances of the same proposal ([#108](https://github.com/kano-lab/lab-resource-manager/issues/108)) ([6d4997e](https://github.com/kano-lab/lab-resource-manager/commit/6d4997e9de481b1c442077977b58ea78cf0238ab))

## [1.5.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.4.1...v1.5.0) (2026-07-27)


### Features

* group post-hoc reservation proposals and make acceptance idempotent ([#104](https://github.com/kano-lab/lab-resource-manager/issues/104)) ([791710c](https://github.com/kano-lab/lab-resource-manager/commit/791710c147b062738cb5bb505c48bbcea3d95f15))
* show the reserver's OS user name and reservation id on the calendar ([#105](https://github.com/kano-lab/lab-resource-manager/issues/105)) ([3174136](https://github.com/kano-lab/lab-resource-manager/commit/3174136f129f41d707972f6b5dcc614e60e8372a))


### Bug Fixes

* detect conflicts against reservations that have already ended ([#106](https://github.com/kano-lab/lab-resource-manager/issues/106)) ([401cea7](https://github.com/kano-lab/lab-resource-manager/commit/401cea7e7c084b9f7a7b874276e34ea45515d2ce))

## [1.4.1](https://github.com/kano-lab/lab-resource-manager/compare/v1.4.0...v1.4.1) (2026-07-25)


### Bug Fixes

* clarify unauthorized-usage DM wording ([#97](https://github.com/kano-lab/lab-resource-manager/issues/97)) ([fbc357a](https://github.com/kano-lab/lab-resource-manager/commit/fbc357a6639c92d671c6fa6507ab9e0fdc316bf6))

## [1.4.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.3.1...v1.4.0) (2026-07-25)


### Features

* expose reservations to MCP agents via an embedded HTTP/SSE server ([#98](https://github.com/kano-lab/lab-resource-manager/issues/98)) ([b8f2aa8](https://github.com/kano-lab/lab-resource-manager/commit/b8f2aa8afa6badddd630a6b98b903b0f8b4d7490))

## [1.3.1](https://github.com/kano-lab/lab-resource-manager/compare/v1.3.0...v1.3.1) (2026-07-24)


### Bug Fixes

* repair GPU observation DM delivery and spam issues ([#95](https://github.com/kano-lab/lab-resource-manager/issues/95)) ([cf52617](https://github.com/kano-lab/lab-resource-manager/commit/cf52617e9a292c432cf4a1feb6e82257243089e7))

## [1.3.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.2.0...v1.3.0) (2026-07-24)


### Features

* link OS usernames to email via the /link-user modal ([#93](https://github.com/kano-lab/lab-resource-manager/issues/93)) ([7944add](https://github.com/kano-lab/lab-resource-manager/commit/7944add963bfa0ca62a7dfd700d6a242188642a4))


### Bug Fixes

* skip unauthorized-usage notification when identity is unresolvable ([#90](https://github.com/kano-lab/lab-resource-manager/issues/90)) ([a42cb41](https://github.com/kano-lab/lab-resource-manager/commit/a42cb4170cf46ab1e04a6b0cb21d50766ae7c171))

## [1.2.0](https://github.com/kano-lab/lab-resource-manager/compare/v1.1.1...v1.2.0) (2026-07-24)


### Features

* lay groundwork for real-server GPU usage observation ([#86](https://github.com/kano-lab/lab-resource-manager/issues/86)) ([4a38e62](https://github.com/kano-lab/lab-resource-manager/commit/4a38e625e756920662002e6ccf93b8b6f7cb7474))
* report all conflicting resources, not just the first ([#82](https://github.com/kano-lab/lab-resource-manager/issues/82)) ([7f2b660](https://github.com/kano-lab/lab-resource-manager/commit/7f2b660a58f95a11e95445dbd3b4b00218647418))


### Bug Fixes

* Handle unpinned toolchain/dependency drift breaking CI ([#84](https://github.com/kano-lab/lab-resource-manager/issues/84)) ([479e6b1](https://github.com/kano-lab/lab-resource-manager/commit/479e6b1aa15511d84e674ae4ca907b038481f352))
* Preserve notes when parsing Google Calendar event descriptions ([#81](https://github.com/kano-lab/lab-resource-manager/issues/81)) ([3cb1ebc](https://github.com/kano-lab/lab-resource-manager/commit/3cb1ebc3ab21aa6b0dedc17ee60b41b06b1d7ba5))
* Preserve notes written before the managed-section begin marker ([#88](https://github.com/kano-lab/lab-resource-manager/issues/88)) ([bd566e5](https://github.com/kano-lab/lab-resource-manager/commit/bd566e50e5b24404c106d4473b512f1279a2ffee))
