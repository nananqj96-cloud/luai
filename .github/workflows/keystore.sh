#!/usr/bin/env bash
# The keystore an APK is signed with, written into `keystore.env` as KS / KSPASS.
#
# Two secrets make this build sign with the repository's own key:
#
#   ANDROID_KEYSTORE          base64 of a .jks (`base64 -w0 my.jks`)
#   ANDROID_KEYSTORE_PASSWORD its store password (and key password, alias `rustcord`)
#
# A stable key is what lets a phone update the app in place. Without them a key is
# generated here, used once and lost with the runner — so the next build's APK has to be
# uninstalled before it will install. That is said out loud as an annotation, because it
# is the kind of thing that otherwise gets discovered on a phone at 1am.
#
# Usage: keystore.sh <path to write> <env file to write>
set -uo pipefail

ks="${1:?keystore path}"
envfile="${2:?env file}"
mkdir -p "$(dirname "$ks")"
# Absolute, because a keystore path is handed to tools that run from a directory of
# their own (cargo-apk cds into target-android/release/apk before calling apksigner).
case "$ks" in /*) ;; *) ks="$PWD/$ks" ;; esac

if [ -n "${ANDROID_KEYSTORE_B64:-}" ]; then
    if printf '%s' "$ANDROID_KEYSTORE_B64" | base64 -d > "$ks" 2>/dev/null && [ -s "$ks" ]; then
        echo "::notice::signing with the repository's key (ANDROID_KEYSTORE)"
        KS="$ks"
        KSPASS="${ANDROID_KEYSTORE_PASSWORD:-android}"
        printf 'export KS=%s\nexport KSPASS=%s\n' "\"$KS\"" "\"$KSPASS\"" > "$envfile"
        exit 0
    fi
    echo "::warning::ANDROID_KEYSTORE is set but did not decode to a file; falling back to a generated key"
fi

pass="rustcord-ci-$(date -u +%Y%m%d)"
keytool="${JAVA_HOME:+$JAVA_HOME/bin/keytool}"
command -v keytool >/dev/null 2>&1 && keytool="$(command -v keytool)"
if [ ! -x "$keytool" ]; then
    echo "::error::no keytool (JDK) on this runner: cannot sign anything"
    exit 1
fi
"$keytool" -genkeypair -v -keystore "$ks" -storepass "$pass" -keypass "$pass" \
    -alias rustcord -keyalg RSA -keysize 2048 -validity 1095 \
    -dname "CN=Discord Rohie, OU=CI preview builds, O=RustCord fork, C=US" > /dev/null 2>&1
if [ ! -s "$ks" ]; then
    echo "::error::keytool produced no keystore"
    exit 1
fi
echo "::warning::no ANDROID_KEYSTORE secret: this build generated a signing key, and the runner throws it away, so a phone has to uninstall the previous APK before it will take this one. Set ANDROID_KEYSTORE and ANDROID_KEYSTORE_PASSWORD for a signature that stays the same between builds."
# `export`, so that sourcing this reaches the scripts the step runs afterwards: a plain
# assignment would stay in the step's shell and `package-apk.sh` would find no keystore.
printf 'export KS=%s\nexport KSPASS=%s\n' "\"$ks\"" "\"$pass\"" > "$envfile"
echo "keystore ready: $ks"
