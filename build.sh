set -e
J=/usr/lib/android-sdk/platforms/android-23/android.jar
npm install --no-audit --no-fund
node tools/assets.js
rm -rf bin gen; mkdir -p bin/classes gen out
bash tools/rust.sh
aapt package -f -m -J gen -M AndroidManifest.xml -S res -I $J
javac --release 8 -Xlint:-options -cp $J -d bin/classes src/*.java gen/com/nexsus/mesh3d/R.java
dalvik-exchange --dex --output=bin/classes.dex bin/classes
aapt package -f -0 arsc -M AndroidManifest.xml -S res -A assets -I $J -F bin/unsigned.apk
(cd bin && aapt add unsigned.apk classes.dex lib/arm64-v8a/libmesh3d.so lib/armeabi-v7a/libmesh3d.so >/dev/null)
zipalign -f 4 bin/unsigned.apk bin/aligned.apk
apksigner sign --ks debug.keystore --ks-pass pass:android --out out/RuBlend.apk bin/aligned.apk
apksigner verify out/RuBlend.apk
