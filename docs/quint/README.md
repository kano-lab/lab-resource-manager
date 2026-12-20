# Formal model of the reservation flow

`find_flow.qnt` models the reservation flow in Slack (from `/reserve` to the result) for one person,
two GPUs and one time window, in [Quint](https://quint-lang.org/). The same promises are checked
against two variants:

| Promise | Previous form (`previous`) | Find-availability flow (`improved`) |
| --- | --- | --- |
| ① Candidates fit what was known when they were shown | holds | holds |
| ② A refusal happens only when someone booked after the candidates were shown, or the in-memory copy was behind | **broken** | holds |
| ③ A refusal always offers alternatives | **broken** | holds |
| ④ Taking time from a yieldable reservation always notifies its holder | holds | holds |
| ⑤ One result per submission, with the reservation's details | holds | holds |
| ⑥ Buttons appear only on live reservations | holds | holds |

The in-memory copy of the calendar may lag behind it (it is refreshed in the background after writes
and every five minutes), and the model lets it.

## Running the checks

```sh
npx @informalsystems/quint run    docs/quint/find_flow.qnt --main=improved --invariant=allPromises --max-steps=12 --max-samples=20000
npx @informalsystems/quint verify docs/quint/find_flow.qnt --main=improved --invariant=allPromises --max-steps=10
npx @informalsystems/quint run    docs/quint/find_flow.qnt --main=previous --invariant=refusedOnlyWhenBeaten
```

`verify` uses Apalache (Java required) and explores every sequence of up to 10 steps.
