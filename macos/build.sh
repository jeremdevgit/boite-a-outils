#!/bin/zsh
# Compile « Boîte à outils.app » (Apple Silicon + Intel) dans ./build
set -e
cd "$(dirname "$0")"
APP="build/Boîte à outils.app"
BIN="BoiteAOutils"

# Sparkle (mise à jour automatique) : récupéré par SwiftPM, embarqué dans le bundle.
(cd .. && swift package resolve >/dev/null)
SPARKLE_FW="$(find ../.build/artifacts -type d -path '*macos-arm64_x86_64/Sparkle.framework' | head -1)"
[[ -d "$SPARKLE_FW" ]] || { echo "✗ Sparkle introuvable dans .build/artifacts" >&2; exit 1; }

if [[ ! -f Resources/AppIcon.icns ]]; then
  echo "→ Génération de l'icône"
  swift Resources/make_icon.swift build
  iconutil -c icns build/AppIcon.iconset -o Resources/AppIcon.icns
fi

echo "→ Compilation"
mkdir -p build
# Les deux architectures en parallèle ; -file-prefix-map retire le chemin local des sources du binaire.
pids=()
for arch in arm64 x86_64; do
  swiftc -O -swift-version 5 -parse-as-library -target $arch-apple-macos14 \
    -F "${SPARKLE_FW:h}" -framework Sparkle -Xlinker -rpath -Xlinker @executable_path/../Frameworks \
    -module-cache-path "$PWD/build/ModuleCache" -file-prefix-map "$PWD=." Sources/*.swift -o build/$BIN-$arch &
  pids+=($!)
done
for pid in $pids; do wait "$pid" || exit 1; done

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
# App non sandboxée : les services XPC de Sparkle ne sont pas nécessaires.
cp -R "$SPARKLE_FW" "$APP/Contents/Frameworks/"
rm -rf "$APP/Contents/Frameworks/Sparkle.framework/Versions/B/XPCServices" "$APP/Contents/Frameworks/Sparkle.framework/XPCServices"
lipo -create build/$BIN-arm64 build/$BIN-x86_64 -output "$APP/Contents/MacOS/$BIN"
cp Resources/Info.plist "$APP/Contents/"
cp Resources/AppIcon.icns Resources/Licences.txt "$APP/Contents/Resources/"
# Traductions : un dossier .lproj par langue (le texte français sert de clé ; anglais en repli).
cp -R Resources/*.lproj "$APP/Contents/Resources/"
xattr -cr "$APP"
# Certificat local stable : les autorisations macOS restent valides d'une version à l'autre.
IDENTITY="Boite a outils (local)"
if ! security find-certificate -c "$IDENTITY" >/dev/null 2>&1; then
  echo "  (certificat local absent : signature ad hoc, les autorisations devront être redonnées après chaque mise à jour)"
  IDENTITY="-"
fi
# Signature de l'intérieur vers l'extérieur : bundle cohérent (aides de Sparkle, framework, puis app).
SPK="$APP/Contents/Frameworks/Sparkle.framework/Versions/B"
for item in "$SPK/Autoupdate" "$SPK/Updater.app" "$APP/Contents/Frameworks/Sparkle.framework" "$APP"; do
  codesign --force -s "$IDENTITY" "$item"
done
codesign --verify --deep --strict "$APP"
echo "✓ $APP"
