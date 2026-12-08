# F01 · Foundation

Give every pilot task the same starting point so we can reproduce a result and compare the Rust runtime with the version of GBVM that game developers actually received.

## 2026-12-07 · Selected the reference runtime

GB Studio 4.3.3 was the latest stable release. We verified the exact GBVM revision it shipped and recorded it in the project baseline, commit `6f46187`. That gives us a fixed reference even as upstream development continues. [Release verification](release-selection.json)

Next, identify the version of GBDK, the Game Boy development kit, used by that release. We can do this while physical Chromatic testing is deferred.
