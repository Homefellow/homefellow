# Check that fast tests catch known mistakes

From the root of a trusted local checkout or source export, run one of these
offline experiments with its toolchain and locked dependencies already installed.

```sh
python3 -IB tools/verification/mutations/run.py --warm --jobs 4
# On an Apple silicon Mac with Xcode, XcodeGen and an iOS simulator runtime
python3 -IB tools/verification/mutations/run.py --ios --warm
```

The Rust run drops an Undo that arrived before its target, then separately
replays an old calendar-sharing choice over a newer one. The tests must catch
the reappearing to-do on Jo's device and the change from Off to Everything.
The iOS run restores the preview bug that credited Sam after switching to Jo.
It checks the mounted screen's author assertion on a disposable iPhone simulator.

The runner copies the current inputs, including local edits. It first requires
each unmodified test to pass. It changes one implementation at a time, reruns
the exact test and checks the failure against the named assertion in the same
test source. Raw child output stays private. A caught mutation establishes
coverage only for that specific mistake. Keep separate tests for actual gestures,
keyboards, launches and other platform behavior.

* Exit 0 means all selected regressions were caught.
* Exit 1 means a changed implementation still passed its test. Review the
  behavior and assertion before relying on that test.
* Exit 2 means incomplete evidence. Check for a changed source pattern, a
  failing baseline, a build failure, unavailable tooling or an unexpected result.
  A stale recipe needs review against the current implementation and test.

Without `--warm`, the entire copy and its build products are temporary. With it,
only Cargo outputs and a cache marker persist under
`.homefellow/mutations-rust` or `.homefellow/mutations-ios`. Each cache allows
one run at a time. Use `python3 -IB tools/verification/mutations/test_mutations.py`
to exercise classification and failure handling without either platform toolchain.
