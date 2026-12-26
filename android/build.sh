#!/bin/bash
# Builds and signs the Android app: android/build/HouseLights-Remote.apk, and .aab for Google Play. No Gradle and no Android Studio: only a Java kit
# and three of Google's Android tools, in ~/.houselights-android (or $HOUSELIGHTS_ANDROID):
#   jdk/                       Temurin JDK 21, unpacked
#   build-tools/android-16/    build-tools_r36.1_macosx.zip, unpacked
#   platform/android-36/       platform-36_r02.zip, unpacked
#   zxing/core-3.5.4.jar       reads QR codes (Apache License 2.0), from repo1.maven.org/maven2/com/google/zxing/core/3.5.4
#   bundletool/bundletool-all-1.18.3.jar   makes the .aab, from github.com/google/bundletool/releases
# The key is ~/.houselights-keys/android.jks, with its password beside it. It is made here the first time. KEEP A COPY OF
# BOTH: phones only take an update that is signed with the same key.
set -euo pipefail
cd "$(dirname "$0")"
VERSION=1.6
CODE=7        # one more with every version that is given out

home="${HOUSELIGHTS_ANDROID:-$HOME/.houselights-android}"
export JAVA_HOME="$home/jdk/Contents/Home"
export PATH="$JAVA_HOME/bin:$home/build-tools/android-16:$PATH"
platform="$home/platform/android-36/android.jar"
[ -f "$platform" ] && [ -x "$JAVA_HOME/bin/javac" ] || { echo "The Android tools are not in $home: see the top of this script." >&2; exit 1; }
zxing="$home/zxing/core-3.5.4.jar"
echo "71de5d89341b5fcf5dd89da7f44e84d825d0e084cdf3ec77c9abe26b0f0ceb13  $zxing" | shasum -a 256 -c - > /dev/null

bundletool="$home/bundletool/bundletool-all-1.18.3.jar"
echo "a099cfa1543f55593bc2ed16a70a7c67fe54b1747bb7301f37fdfd6d91028e29  $bundletool" | shasum -a 256 -c - > /dev/null

keys="$HOME/.houselights-keys"
if [ ! -f "$keys/android.jks" ]; then
  mkdir -p "$keys"
  (umask 077; openssl rand -hex 24 > "$keys/android.jks.pass"
   keytool -genkeypair -keystore "$keys/android.jks" -storetype PKCS12 -storepass:file "$keys/android.jks.pass" -alias houselights \
     -keyalg RSA -keysize 4096 -sigalg SHA256withRSA -validity 18250 -dname "CN=HouseLights")
  echo "Made a new signing key, $keys/android.jks. Keep a copy of it and of android.jks.pass."
fi

# The practice remote (Try without a Mac), made from the phone page as it is now.
python3 ../scripts/practice-page.py --offline
# What the Privacy button shows: the privacy text as plain text, without its contact as long as there is none.
python3 -I - <<'TEXT'
import html, re
text = open("play/privacy-en.md", encoding="utf8").read().split("\n", 1)[1]
if "[contact]" in text:
    text = text.split("## Contact")[0]
    print("NOT ready for Google Play: play/privacy-en.md has no contact yet.")
parts = []
for part in re.split(r"\n\s*\n|\n(?=- )", re.sub(r"(?m)^(## .*)$", r"\1\n", text.replace("**", "")).strip()):
    part = " ".join(part.split())
    if part.startswith("## "): part = "\n" + part[3:].upper()
    parts.append("\u2022 " + part[2:] if part.startswith("- ") else part)
text = "\n".join(p for p in parts if p.strip())
# The same text as the page that Google Play links to.
lines = [html.escape(p.strip()) for p in parts if p.strip()]
body = re.sub(r"((?:<li>.*</li>\n?)+)", r"<ul>\1</ul>\n", "\n".join(
    f"<li>{l[2:]}</li>" if l.startswith("\u2022 ") else f"<h2>{l.capitalize()}</h2>" if l.isupper() else f"<p>{l}</p>" for l in lines))
open("../site/privacy/index.html", "w", encoding="utf8").write(f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Privacy: HouseLights Remote</title>
<style>body{{margin:0 auto;padding:32px 20px;max-width:42rem;background:#111317;color:#e6e9ee;font:17px/1.6 system-ui,sans-serif}}h1{{line-height:1.2}}h2{{margin-top:2em;font-size:1.15rem;color:#ffb64d}}</style>
</head><body><h1>Privacy policy: HouseLights Remote for Android</h1>
{body}
</body></html>
""")
open("assets/privacy.txt", "w", encoding="utf8").write(text.strip() + "\n")
TEXT

rm -rf build
mkdir -p build/classes build/dex
aapt2 compile --dir res -o build/res.zip
aapt2 link -o build/base.apk -I "$platform" --manifest AndroidManifest.xml -A assets --java build/gen --min-sdk-version 24 --target-sdk-version 36 \
  --version-code "$CODE" --version-name "$VERSION" build/res.zip
javac -Xlint:all,-deprecation,-options -Werror --release 8 -cp "$platform:$zxing" -d build/classes src/com/theokun/houselights/*.java build/gen/com/theokun/houselights/*.java
# R8 leaves out all that is not used, which is nine tenths of ZXing. Names stay, so that a fault report can be read.
cat > build/rules.txt <<'RULES'
-dontobfuscate
-keep public class com.theokun.houselights.MainActivity { public <init>(); }
-keepattributes SourceFile,LineNumberTable
RULES
java -cp "$home/build-tools/android-16/lib/d8.jar" com.android.tools.r8.R8 --release --lib "$platform" --min-api 24 \
  --pg-conf build/rules.txt --output build/dex "$zxing" $(find build/classes -name '*.class')
(cd build/dex && zip -q -X ../base.apk classes.dex)
zipalign -f -P 16 4 build/base.apk build/aligned.apk
apksigner sign --ks "$keys/android.jks" --ks-pass "file:$keys/android.jks.pass" --out build/HouseLights-Remote.apk build/aligned.apk
apksigner verify --min-sdk-version 24 build/HouseLights-Remote.apk

# The same app as a bundle, which is what Google Play takes. Signed with the same key.
aapt2 link --proto-format -o build/proto.apk -I "$platform" --manifest AndroidManifest.xml -A assets --min-sdk-version 24 --target-sdk-version 36 \
  --version-code "$CODE" --version-name "$VERSION" build/res.zip
mkdir -p build/bundle/manifest build/bundle/dex
unzip -q build/proto.apk -d build/bundle
mv build/bundle/AndroidManifest.xml build/bundle/manifest/
cp build/dex/classes.dex build/bundle/dex/
(cd build/bundle && zip -q -X -r ../base.zip .)
java -jar "$bundletool" build-bundle --modules=build/base.zip --output=build/HouseLights-Remote.aab
jarsigner -sigalg SHA256withRSA -digestalg SHA-256 -keystore "$keys/android.jks" -storepass:file "$keys/android.jks.pass" build/HouseLights-Remote.aab houselights > /dev/null
java -jar "$bundletool" validate --bundle=build/HouseLights-Remote.aab > /dev/null
echo "android/build/HouseLights-Remote.apk and .aab, version $VERSION ($CODE), $(($(stat -f %z build/HouseLights-Remote.apk) / 1024)) KB"
