# Android display builds

**Historical measurements.** These observations explain the size settings
in the [Android core build](../../apps/android/scripts/build-core.sh).
They do not establish a support list or predict the size of a current APK.

## 4.3 · Native library size

On an arm64 API 26 build without local Ask, the default release library
measured 10.4 MB. With link-time optimization, size optimization and one
code generation unit it measured 6.7 MB. The respective compressed sizes
were 4.7 MB and 3.4 MB. A separate arm64 build with local Ask included
a much larger inference runtime. Compare equivalent features and ABIs
when repeating the measurement.

A device that loads the core can still lack memory for a model or have
a display that is hard to read at kitchen distance. Check access, legibility,
touch targets, rotation, idle behavior and recovery from power loss on
the actual device. See [Android setup](../../apps/android/README.md) and
[Family Screen](../adr/004-family-screen.md).
