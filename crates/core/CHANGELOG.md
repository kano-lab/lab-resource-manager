# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1](https://github.com/kano-lab/lab-resource-manager/compare/lab-resource-manager-core-v0.2.0...lab-resource-manager-core-v0.2.1) - 2026-12-20

### Added

- rebuild the reservation screens after the second review ([#274](https://github.com/kano-lab/lab-resource-manager/pull/274))
- give rooms a capacity and find rooms for a number of people ([#272](https://github.com/kano-lab/lab-resource-manager/pull/272))
- keep both parts when a yieldable reservation is overlapped in the middle ([#271](https://github.com/kano-lab/lab-resource-manager/pull/271))
- prefer NVLink by default and say who yields what ([#270](https://github.com/kano-lab/lab-resource-manager/pull/270))

## [0.2.0](https://github.com/kano-lab/lab-resource-manager/compare/lab-resource-manager-core-v0.1.0...lab-resource-manager-core-v0.2.0) - 2026-12-20

### Added

- open the find-availability modal from /free and suggest DM lengths ([#259](https://github.com/kano-lab/lab-resource-manager/pull/259))
- edit on the confirmation and offer alternatives when beaten to it ([#258](https://github.com/kano-lab/lab-resource-manager/pull/258))
- suggest reservation lengths from recent reservations ([#257](https://github.com/kano-lab/lab-resource-manager/pull/257))
- open a find-availability modal from /reserve ([#255](https://github.com/kano-lab/lab-resource-manager/pull/255))
- take the overlapped time from a yieldable reservation ([#254](https://github.com/kano-lab/lab-resource-manager/pull/254))
- let a reservation say whether others may book over it ([#253](https://github.com/kano-lab/lab-resource-manager/pull/253))
- find reservation candidates for a requirement ([#252](https://github.com/kano-lab/lab-resource-manager/pull/252))
- keep the requirement a reservation was made for ([#251](https://github.com/kano-lab/lab-resource-manager/pull/251))
- describe GPU memory and NVLink groups in the resource configuration ([#250](https://github.com/kano-lab/lab-resource-manager/pull/250))
- answer availability questions from an in-memory copy of the calendar ([#240](https://github.com/kano-lab/lab-resource-manager/pull/240))

### Fixed

- say キャンセル for cancelling, and 今すぐ返却 on the end-now button ([#261](https://github.com/kano-lab/lab-resource-manager/pull/261))
