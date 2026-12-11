#!/bin/zsh
# Crée les installateurs (.dmg et .pkg) de la Boîte à outils dans ./dist, plus l'archive de mise à jour
# Sparkle (.zip) et l'appcast.xml signé : à téléverser dans la release GitHub (l'app lit
# releases/download/canal-maj-macos/appcast.xml : release permanente « canal-maj-macos », préversion donc jamais
# « latest », indépendante des releases Windows ; voir macos/README.md).
#
# Variables :
#   RELEASE_TAG=v2.4.1        tag de la release GitHub qui hébergera le .zip (obligatoire)
#   PUBLISH_APPCAST=1         après avoir publié la release RELEASE_TAG (le .zip doit exister) : met à jour
#                             l'appcast de la release « canal-maj-macos » avec gh (créée si absente)
#   SPARKLE_KEY_FILE=/chemin  clé privée Sparkle (base64 de la graine Ed25519 de 32 octets) ;
#                             défaut /Volumes/Cles-jeremdevgit/boite-a-outils-macos/sparkle-cle-privee.txt
# Le numéro de build (CFBundleVersion dans Resources/Info.plist) doit augmenter à chaque version :
# c'est lui que Sparkle compare.
set -e
cd "$(dirname "$0")"
SPARKLE_KEY_FILE=${SPARKLE_KEY_FILE:-/Volumes/Cles-jeremdevgit/boite-a-outils-macos/sparkle-cle-privee.txt}
if [[ ! -r "$SPARKLE_KEY_FILE" ]]; then
  echo "✗ Clé de signature Sparkle introuvable : $SPARKLE_KEY_FILE" >&2
  echo "  Monte le volume chiffré « Cles-jeremdevgit » (ou indique SPARKLE_KEY_FILE=/chemin/cle.txt) puis relance." >&2
  exit 1
fi
if [[ -z "$RELEASE_TAG" ]]; then
  echo "✗ RELEASE_TAG manquant (ex. RELEASE_TAG=v2.4.1) : nécessaire à l'URL de l'archive dans l'appcast." >&2
  exit 1
fi
./build.sh
APP="build/Boîte à outils.app"
VERSION=$(defaults read "$PWD/$APP/Contents/Info" CFBundleShortVersionString)
echo "→ Contrôle de la clé Sparkle"
KEYTMP="$(mktemp -d)"; trap 'rm -rf "$KEYTMP"' EXIT
{ printf '\x30\x2e\x02\x01\x00\x30\x05\x06\x03\x2b\x65\x70\x04\x22\x04\x20'; tr -d '[:space:]' < "$SPARKLE_KEY_FILE" | base64 -d; } > "$KEYTMP/priv.der"
[[ "$(stat -f %z "$KEYTMP/priv.der")" == 48 ]] || { echo "✗ Clé Sparkle invalide : base64 d'une graine Ed25519 de 32 octets attendu." >&2; exit 1; }
openssl pkey -inform DER -in "$KEYTMP/priv.der" -pubout -outform DER -out "$KEYTMP/pub.der"
DERIVED_PUB="$(tail -c 32 "$KEYTMP/pub.der" | base64)"
EMBEDDED_PUB="$(plutil -extract SUPublicEDKey raw "$APP/Contents/Info.plist")"
if [[ "$DERIVED_PUB" != "$EMBEDDED_PUB" ]]; then
  echo "✗ La clé privée Sparkle ne correspond pas à SUPublicEDKey de l'app (Resources/Info.plist)." >&2
  echo "  dérivée : $DERIVED_PUB" >&2; echo "  Info.plist : $EMBEDDED_PUB" >&2; exit 1
fi
OUT="$PWD/dist"
mkdir -p "$OUT"
STAGE="build/dmg"

echo "→ Image disque"
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
cat > "$STAGE/Lisez-moi.txt" <<TXT
Boîte à outils $VERSION — installation

1. Glissez « Boîte à outils » sur le dossier « Applications ».
2. Ouvrez-la depuis le Launchpad ou le dossier Applications.

Une version déjà installée est simplement remplacée (vos réglages sont conservés).

Si macOS indique que l'app ne peut pas être vérifiée :
Réglages Système › Confidentialité et sécurité › « Ouvrir quand même ».

Créé par jeremdevgit — https://github.com/jeremdevgit

Conseillé : Réglages Système › Confidentialité et sécurité ›
Accès complet au disque › ajoutez « Boîte à outils ».
TXT
DMG="$OUT/Boite-a-outils-$VERSION.dmg"
rm -f "$DMG"
hdiutil create -quiet -volname "Boîte à outils $VERSION" -srcfolder "$STAGE" -ov -format UDZO -fs HFS+ "$DMG" >/dev/null

echo "→ Paquet d'installation"
PKGROOT="build/pkgroot"
rm -rf "$PKGROOT" && mkdir -p "$PKGROOT/Applications"
cp -R "$APP" "$PKGROOT/Applications/"
# pkgbuild/mkbom attend la forme Unicode décomposée du nom du paquet.
python3 - "$PKGROOT/Applications" <<'PY_NORMALIZE'
import pathlib, sys, unicodedata
p = pathlib.Path(sys.argv[1]) / "Boîte à outils.app"
t = p.with_name("BoiteAOutils-normalizing.app")
p.rename(t)
t.rename(p.with_name(unicodedata.normalize("NFD", p.name)))
PY_NORMALIZE

PKG="$OUT/Boite-a-outils-$VERSION.pkg"
# Toujours installer dans /Applications (sinon macOS peut « mettre à jour » une copie trouvée ailleurs)
pkgbuild --analyze --root "$PKGROOT" build/component.plist >/dev/null
plutil -replace 0.BundleIsRelocatable -bool false build/component.plist
pkgbuild --root "$PKGROOT" --ownership recommended --scripts Resources/pkg-scripts --component-plist build/component.plist --identifier com.boiteaoutils.mac \
         --version "$VERSION" --install-location / "$PKG" >/dev/null

echo "→ Archive de mise à jour et appcast signé"
SIGN_UPDATE="$(find ../.build/artifacts -type f -path '*/Sparkle/bin/sign_update' | head -1)"
[[ -x "$SIGN_UPDATE" ]] || { echo "✗ sign_update introuvable dans .build/artifacts" >&2; exit 1; }
ZIP="$OUT/Boite-a-outils-$VERSION.zip"
rm -f "$ZIP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
SIG="$("$SIGN_UPDATE" --ed-key-file "$SPARKLE_KEY_FILE" "$ZIP")"   # sparkle:edSignature="…" length="…"
BUILD=$(defaults read "$PWD/$APP/Contents/Info" CFBundleVersion)
VERSION="$VERSION" BUILD="$BUILD" TAG="$RELEASE_TAG" SIG="$SIG" ZIP_NAME="$(basename "$ZIP")" python3 -I - > "$OUT/appcast.xml" <<'PY'
import os, re, html, pathlib
v, b, tag = os.environ["VERSION"], os.environ["BUILD"], os.environ["TAG"]
log = pathlib.Path("../CHANGELOG.md").read_text(encoding="utf-8")
m = re.search(r"^## [^\n]*macOS " + re.escape(v) + r"\b[^\n]*\n(.*?)(?=^## |\Z)", log, re.S | re.M)
if not m:
    raise SystemExit(f"✗ Section « macOS {v} » introuvable dans CHANGELOG.md (notes de version vides interdites).")
notes = m.group(1).split("### English")[0].strip()[:4000]
body = html.escape(notes)   # texte brut uniquement
print(f"""<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Boîte à outils (macOS)</title>
    <item>
      <title>Version {v}</title>
      <sparkle:version>{b}</sparkle:version>
      <sparkle:shortVersionString>{v}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>14.0</sparkle:minimumSystemVersion>
      <description><![CDATA[<div style="white-space: pre-wrap; font-family: -apple-system, sans-serif;">{body.replace("]]>", "]]&gt;")}</div>]]></description>
      <enclosure url="https://github.com/jeremdevgit/boite-a-outils/releases/download/{tag}/{os.environ["ZIP_NAME"]}" type="application/octet-stream" {os.environ["SIG"]}/>
    </item>
  </channel>
</rss>""")
PY

# Contrôle indépendant : la signature écrite dans l'appcast doit se vérifier avec la clé publique de l'app.
grep -o 'sparkle:edSignature="[^"]*"' "$OUT/appcast.xml" | cut -d'"' -f2 | base64 -d > "$KEYTMP/sig.bin"
openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$KEYTMP/pub.der" -in "$ZIP" -sigfile "$KEYTMP/sig.bin" >/dev/null \
  || { echo "✗ La signature de l'appcast ne se vérifie pas avec la clé publique de l'app." >&2; exit 1; }

# Ne laisse aucune copie de l'app hors de l'installateur (évite les doublons Spotlight / « Ouvrir avec »)
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$APP" 2>/dev/null || true
rm -rf build
(cd "$OUT" && shasum -a 256 "Boite-a-outils-$VERSION.dmg" "Boite-a-outils-$VERSION.pkg" "Boite-a-outils-$VERSION.zip" > SHA256SUMS-macos.txt)

echo "✓ $DMG"
echo "✓ $PKG"
echo "✓ $ZIP + $OUT/appcast.xml"

if [[ "$PUBLISH_APPCAST" == 1 ]]; then
  echo "→ Mise à jour de la release permanente canal-maj-macos"
  gh release view canal-maj-macos >/dev/null 2>&1 || gh release create canal-maj-macos --prerelease --latest=false \
    --title "Canal de mise à jour macOS" --notes "Release technique : contient appcast.xml lu par la Boîte à outils (macOS). Ne pas supprimer."
  gh release upload canal-maj-macos "$OUT/appcast.xml" --clobber
else
  echo "Étape suivante, une fois la release $RELEASE_TAG publiée avec le .zip : PUBLISH_APPCAST=1 (ou)"
  echo "  gh release upload canal-maj-macos \"$OUT/appcast.xml\" --clobber"
fi
