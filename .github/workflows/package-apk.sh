#!/usr/bin/env bash
# Put DiscordRohie-android-arm64.apk together, and make sure it contains the program.
#
#   $1: the APK cargo-apk built, if it built one over 5 MB
#
# cargo-apk is preferred: it reads [package.metadata.android] from
# apps/rustcord/Cargo.toml and writes the manifest from it. It is not trusted on its own,
# because a build of this fork signed an APK whose librustcord.so entry was 1087 bytes —
# the program itself is about 25 MB — and then panicked reading cargo's artifacts back.
# An APK like that installs and does nothing, which is the worst kind of build to ship:
# it looks like success. So the library inside the file is measured, and when it is not
# the library the compile step built, the APK is assembled here with the SDK's own
# aapt2, zipalign and apksigner instead.
#
# Needs KS / KSPASS from keystore.sh in the environment.
set -uo pipefail

candidate="${1:-}"
out="DiscordRohie-android-arm64.apk"
so="target-android/aarch64-linux-android/release/librustcord.so"
crate="apps/rustcord/Cargo.toml"

inside() { unzip -l "$1" 2>/dev/null | awk '/lib/arm64-v8a\/librustcord\.so$/ {print $1; exit}'; }

if [ -n "$candidate" ] && [ -f "$candidate" ]; then
    have="$(inside "$candidate")"
    echo "cargo-apk built $candidate with a ${have:-0}-byte library inside"
    if [ -n "${have:-}" ] && [ "${have:-0}" -gt 5000000 ]; then
        cp "$candidate" "$out"
        echo "$out is cargo-apk's, from $candidate"
        exit 0
    fi
    echo "::warning::cargo-apk's APK holds a ${have:-0}-byte librustcord.so; it would install and do nothing, so it is packaged again with aapt2"
fi

# ---- the same thing, by hand ----
if [ ! -f "$so" ]; then
    echo "::error::$so is missing: the compile step did not produce the library"
    exit 1
fi
size="$(stat -c %s "$so")"
echo "the library the compile step built: $size bytes"
if [ "$size" -lt 5000000 ]; then
    echo "::error::the built library is only $size bytes: none of the program is in it (see docs/android.md)"
    exit 1
fi
if [ -z "${KS:-}" ] || [ -z "${KSPASS:-}" ]; then
    echo "::error::no keystore (keystore.sh did not run or failed)"
    exit 1
fi

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}"
bt="$(ls -d "$sdk"/build-tools/* 2>/dev/null | sort -V | tail -1)"
platform="$(ls -d "$sdk"/platforms/* 2>/dev/null | sort -V | tail -1)/android.jar"
ndk="${ANDROID_NDK_HOME:-}"
cxx="$(find "$ndk"/toolchains/llvm/prebuilt -path '*sysroot/usr/lib/aarch64-linux-android/libc++_shared.so' 2>/dev/null | head -1)"
aapt2="${bt}/aapt2"
[ -x "$aapt2" ] || aapt2="$(command -v aapt2 || true)"
if [ -z "$bt" ] || [ ! -x "${aapt2:-}" ] || [ ! -f "$platform" ]; then
    echo "::error::no Android SDK build-tools/aapt2 or platform jar under $sdk"
    exit 1
fi

# The manifest mirrors [package.metadata.android] in apps/rustcord/Cargo.toml, which is
# what cargo-apk would have used; read from it rather than repeating it where possible.
pkg="$(sed -n 's/^[[:space:]]*package = "\([^"]*\)".*/\1/p' "$crate" | head -1)"
label="$(sed -n 's/^[[:space:]]*label = "\([^"]*\)".*/\1/p' "$crate" | tail -1)"
min_sdk="$(sed -n '/^\[package.metadata.android.sdk\]/,/^\[/p' "$crate" | sed -n 's/^[[:space:]]*min_sdk_version = \([0-9]*\).*/\1/p' | head -1)"
target_sdk="$(sed -n '/^\[package.metadata.android.sdk\]/,/^\[/p' "$crate" | sed -n 's/^[[:space:]]*target_sdk_version = \([0-9]*\).*/\1/p' | head -1)"
version="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$crate" | head -1)"
: "${pkg:=dev.rustcord.app}" "${label:=Discord Rohie}" "${min_sdk:=26}" "${target_sdk:=34}" "${version:=0.0.0}"
IFS=. read -r v_maj v_min v_pat <<< "$version"
v_maj="${v_maj//[^0-9]/}"; v_min="${v_min//[^0-9]/}"; v_pat="${v_pat//[^0-9]/}"
: "${v_maj:=0}" "${v_min:=0}" "${v_pat:=0}"
# A build number in the versionCode so a newer APK can replace an older one signed by the
# same key (which only works once the repository has a real signing key).
run="${GITHUB_RUN_NUMBER:-1}"
[ "$run" -gt 999 ] && run=$((run % 1000))
code=$(( ${v_maj:-0} * 10000000 + ${v_min:-0} * 100000 + ${v_pat:-0} * 1000 + run ))

work=apk-work
rm -rf "$work"
mkdir -p "$work/lib/arm64-v8a"
cp "$so" "$work/lib/arm64-v8a/librustcord.so"
# The C++ runtime cpal's Android backend is built against; the NDK ships it as a shared
# library rather than a static one, so it has to travel in the APK.
[ -n "$cxx" ] && cp "$cxx" "$work/lib/arm64-v8a/libc++_shared.so"

# Anything a tool says has to come back as an annotation: this fork cannot read the
# Actions log, and "aapt2 link failed" on its own has never told anyone why. The first
# lines matter most — when aapt2 rejects an argument it says which one there, and then
# dumps its usage, which is what the tail of the log is full of.
report() {
    [ -f "$1" ] || return 0
    while IFS= read -r line; do
        [ -n "${line// }" ] || continue
        printf '::error::%s | %s\n' "$2" "${line:0:300}"
    done < <(head -n 6 "$1")
}

# The launcher icon, from the same folder cargo-apk would use (see [package.metadata
# .android] in apps/rustcord/Cargo.toml). Without one a phone shows the default icon.
resflags=()
if [ -d "apps/rustcord/android/res" ]; then
    mkdir -p "$work" && cp -r apps/rustcord/android/res "$work/res"
    if "$aapt2" compile --dir "$work/res" -o "$work/res.zip" > "$work/aapt.log" 2>&1; then
        resflags=(-R "$work/res.zip")
    else
        echo "::warning::aapt2 could not compile the launcher icon; shipping without one"
        report "$work/aapt.log" "aapt2 compile"
    fi
fi

cat > "$work/AndroidManifest.xml" <<XML
<?xml version="1.0" encoding="utf-8"?>
<!-- Written by .github/workflows/package-apk.sh; [package.metadata.android] in
     apps/rustcord/Cargo.toml is what says the same thing for cargo-apk. -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="$pkg" android:versionCode="$code" android:versionName="$version">
    <uses-sdk android:minSdkVersion="$min_sdk" android:targetSdkVersion="$target_sdk"/>
    <uses-permission android:name="android.permission.INTERNET"/>
    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE"/>
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS"/>
    <uses-permission android:name="android.permission.RECORD_AUDIO"/>
    <uses-permission android:name="android.permission.MODIFY_AUDIO_SETTINGS"/>
    <supports-screens android:anyDensity="true" android:largeScreens="true" android:xlargeScreens="true"/>
    <application android:label="$label" android:icon="@mipmap/ic_launcher" android:hasCode="false" android:allowBackup="false"
        android:extractNativeLibs="false">
        <activity android:name="android.app.NativeActivity" android:label="$label"
            android:exported="true" android:launchMode="singleTask"
            android:configChanges="orientation|keyboardHidden|screenSize|screenLayout|density|uiMode"
            android:windowSoftInputMode="adjustResize"
            android:theme="@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen">
            <meta-data android:name="android.app.lib_name" android:value="rustcord"/>
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
    </application>
</manifest>
XML

echo "aapt2: $("$aapt2" version 2>&1 | head -1) (build-tools $(basename "$bt")), platform $platform"
link() {
    "$aapt2" link -o "$work/base.apk" --manifest "$1" -I "$platform" \
        --min-sdk-version "$min_sdk" --target-sdk-version "$target_sdk" \
        ${3:-} --version-code "$code" --version-name "$version" > "$2" 2>&1
}
if ! link "$work/AndroidManifest.xml" "$work/link.log" "${resflags[*]}"; then
    echo "::error::aapt2 link failed"
    report "$work/link.log" "aapt2 link"
    # A resource the linked SDK does not accept should not cost the whole APK: try again
    # with no launcher icon at all, which is a worse app but still the app.
    if [ ${#resflags[@]} -gt 0 ]; then
        echo "::warning::linking again without the launcher icon"
        sed 's/ android:icon="@mipmap\/ic_launcher"//' "$work/AndroidManifest.xml" > "$work/AndroidManifest-nores.xml"
        if ! link "$work/AndroidManifest-nores.xml" "$work/link2.log" ""; then
            echo "::error::aapt2 link failed without resources too"
            report "$work/link2.log" "aapt2 retry"
            exit 1
        fi
    else
        exit 1
    fi
fi
cp "$work/base.apk" "$work/app.apk"
# -0: stored, not deflated. The loader mmaps a library out of the APK, which only works
# when it is uncompressed and page-aligned (zipalign -p 4 below).
( cd "$work" && zip -q -0 -r app.apk lib ) > "$work/zip.log" 2>&1 || { echo "::error::adding the libraries failed"; report "$work/zip.log" "zip"; exit 1; }
"$bt/zipalign" -f -p 4 "$work/app.apk" "$work/aligned.apk" > "$work/align.log" 2>&1 || { echo "::error::zipalign failed"; report "$work/align.log" "zipalign"; exit 1; }
if ! "$bt/apksigner" sign --ks "$KS" --ks-pass "pass:$KSPASS" --ks-key-alias rustcord --key-pass "pass:$KSPASS" \
    --min-sdk-version "$min_sdk" --out "$out" "$work/aligned.apk" > "$work/sign.log" 2>&1; then
    echo "::error::apksigner failed (keystore $KS)"
    report "$work/sign.log" "apksigner"
    exit 1
fi
"$bt/apksigner" verify --verbose "$out" > /dev/null 2>&1 && echo "$out verifies" || echo "::warning::$out did not verify with apksigner"

# What a phone will actually load, said out loud: NativeActivity dlopen()s the library by
# name at start-up and the whole app dies if a NEEDED entry is missing. The runner has
# llvm-readelf from the NDK, so the answer is cheap to print and impossible to guess.
echo "=== $out contents"
unzip -l "$out" | tail -n +2 | head -20
"${bt%/*}"/llvm/bin/llvm-readelf -d "$src" 2>/dev/null | grep -i "NEEDED" | sed 's/^/needed: /' | head -20
while IFS= read -r line; do printf '::notice::inside | %s\n' "${line:0:200}"; done < <(unzip -l "$out" | awk 'NR>3 && $4 ~ /\.(so|png|arsc|xml)$/ {print $1" "$4}')
while IFS= read -r line; do printf '::notice::%s\n' "${line:0:200}"; done < <("${bt%/*}"/llvm/bin/llvm-readelf -d "$src" 2>/dev/null | grep -i NEEDED | head -12)
echo "$out built by hand: $(stat -c %s "$out") bytes, versionCode $code ($version)"
