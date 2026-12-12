#!/bin/zsh
# Crée les installateurs (.dmg et .pkg) de la Boîte à outils dans ./dist, plus l'archive de mise à jour
# Sparkle (.zip) et l'appcast.xml signé : à téléverser dans la release GitHub (l'app lit
# releases/download/canal-maj-macos/appcast.xml : release permanente « canal-maj-macos », préversion donc jamais
# « latest », indépendante des releases Windows ; voir macos/README.md).
#
# Variables :
#   RELEASE_TAG=v2.4.1        tag de la release GitHub qui hébergera le .zip (obligatoire, forme vX.Y.Z)
#   SPARKLE_KEY_FILE=/chemin  clé privée Sparkle (base64 de la graine Ed25519 de 32 octets) ;
#                             défaut /Volumes/Cles-jeremdevgit/boite-a-outils-macos/sparkle-cle-privee.txt
#                             (la graine n'est jamais écrite sur le disque)
#   OPENSSL=/chemin/openssl   OpenSSL 3 ou 4 (défaut /opt/homebrew/bin/openssl ; LibreSSL refuse Ed25519)
#
# Deux modes, jamais mélangés :
#   1. construction (par défaut) : build, .dmg, .pkg, .zip, appcast.xml dans ./dist. Ne publie rien.
#   2. PUBLISH_APPCAST=1 RELEASE_TAG=vX.Y.Z : NE RECONSTRUIT PAS. Une fois la release vX.Y.Z publiée avec son .zip,
#      télécharge le .zip de la release, vérifie taille, SHA-256 (SHA256SUMS-macos.txt) et signature EdDSA face au
#      ./dist/appcast.xml existant, refuse si le numéro de build n'est pas strictement supérieur à celui de l'appcast
#      actuellement en ligne, puis seulement téléverse l'appcast sur « canal-maj-macos » (créée si absente).
# Le numéro de build (CFBundleVersion dans Resources/Info.plist) doit augmenter à chaque version :
# c'est lui que Sparkle compare.
set -e
cd "$(dirname "$0")"
OPENSSL=${OPENSSL:-/opt/homebrew/bin/openssl}
"$OPENSSL" version 2>/dev/null | grep -Eq '^OpenSSL [34]' \
  || { echo "✗ OpenSSL 3 ou 4 requis (LibreSSL refuse Ed25519) : brew install openssl, ou OPENSSL=/chemin/openssl." >&2; exit 1; }
if [[ ! "$RELEASE_TAG" =~ ^v[0-9]+(\.[0-9]+)*$ ]]; then
  echo "✗ RELEASE_TAG manquant ou invalide (ex. RELEASE_TAG=v2.4.1) : nécessaire à l'URL de l'archive dans l'appcast." >&2
  exit 1
fi
REPO=jeremdevgit/boite-a-outils
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT INT TERM   # seulement du matériel public

if [[ "$PUBLISH_APPCAST" == 1 ]]; then
  echo "→ Publication de l'appcast (sans reconstruire)"
  APPCAST="$PWD/dist/appcast.xml"
  [[ -f "$APPCAST" ]] || { echo "✗ $APPCAST absent : lance d'abord make_installer.sh sans PUBLISH_APPCAST." >&2; exit 1; }
  META="$(python3 -I - "$APPCAST" "$REPO" "$RELEASE_TAG" <<'PY'
import re, shlex, sys
xml = open(sys.argv[1], encoding="utf-8").read()
repo, tag = sys.argv[2], sys.argv[3]
url = re.search(r'<enclosure url="([^"]+)"', xml).group(1)
name = url.rsplit("/", 1)[-1]
if url != f"https://github.com/{repo}/releases/download/{tag}/{name}" or not re.fullmatch(r"Boite-a-outils-[0-9.]+\.zip", name):
    raise SystemExit(f"✗ L'appcast ne cible pas la release {tag} (URL : {url})")
for k, v in (("ZIP_NAME", name),
             ("ZIP_LENGTH", re.search(r'length="(\d+)"', xml).group(1)),
             ("ZIP_SIG", re.search(r'sparkle:edSignature="([^"]+)"', xml).group(1)),
             ("NEW_BUILD", re.search(r"<sparkle:version>(\d+)</sparkle:version>", xml).group(1))):
    print(f"{k}={shlex.quote(v)}")
PY
)" || exit 1
  eval "$META"
  gh release download "$RELEASE_TAG" -R "$REPO" -p "$ZIP_NAME" -D "$WORK" \
    || { echo "✗ Le .zip $ZIP_NAME est absent de la release $RELEASE_TAG : publie-la d'abord." >&2; exit 1; }
  [[ "$(stat -f %z "$WORK/$ZIP_NAME")" == "$ZIP_LENGTH" ]] || { echo "✗ Taille du .zip publié différente de l'appcast." >&2; exit 1; }
  EXPECTED_SHA="$(awk -v n="$ZIP_NAME" '$2 == n {print $1}' dist/SHA256SUMS-macos.txt)"
  [[ -n "$EXPECTED_SHA" && "$(shasum -a 256 "$WORK/$ZIP_NAME" | cut -d' ' -f1)" == "$EXPECTED_SHA" ]] \
    || { echo "✗ SHA-256 du .zip publié différent de dist/SHA256SUMS-macos.txt." >&2; exit 1; }
  { printf '302a300506032b6570032100' | xxd -r -p; plutil -extract SUPublicEDKey raw Resources/Info.plist | base64 -d; } > "$WORK/pub.der"
  printf '%s' "$ZIP_SIG" | base64 -d > "$WORK/sig.bin"
  "$OPENSSL" pkeyutl -verify -rawin -pubin -keyform DER -inkey "$WORK/pub.der" -in "$WORK/$ZIP_NAME" -sigfile "$WORK/sig.bin" >/dev/null \
    || { echo "✗ Signature EdDSA du .zip publié invalide face à SUPublicEDKey." >&2; exit 1; }
  if gh release view canal-maj-macos -R "$REPO" >/dev/null 2>&1; then
    if gh release download canal-maj-macos -R "$REPO" -p appcast.xml -D "$WORK/canal" >/dev/null 2>&1; then
      CUR_BUILD="$(grep -o '<sparkle:version>[0-9]*' "$WORK/canal/appcast.xml" | head -1 | sed 's/.*>//')"
      if [[ -n "$CUR_BUILD" && "$NEW_BUILD" -le "$CUR_BUILD" ]]; then
        echo "✗ Numéro de build $NEW_BUILD non supérieur à celui de l'appcast en ligne ($CUR_BUILD) : retour en arrière refusé." >&2; exit 1
      fi
    fi
  else
    gh release create canal-maj-macos -R "$REPO" --prerelease --latest=false --title "Canal de mise à jour macOS" \
      --notes "Release technique : contient appcast.xml lu par la Boîte à outils (macOS). Ne pas supprimer."
  fi
  gh release upload canal-maj-macos "$APPCAST" -R "$REPO" --clobber
  echo "✓ appcast publié sur canal-maj-macos (build $NEW_BUILD)"
  exit 0
fi

SPARKLE_KEY_FILE=${SPARKLE_KEY_FILE:-/Volumes/Cles-jeremdevgit/boite-a-outils-macos/sparkle-cle-privee.txt}
if [[ ! -r "$SPARKLE_KEY_FILE" ]]; then
  echo "✗ Clé de signature Sparkle introuvable : $SPARKLE_KEY_FILE" >&2
  echo "  Monte le volume chiffré « Cles-jeremdevgit » (ou indique SPARKLE_KEY_FILE=/chemin/cle.txt) puis relance." >&2
  exit 1
fi
./build.sh
APP="build/Boîte à outils.app"
VERSION=$(defaults read "$PWD/$APP/Contents/Info" CFBundleShortVersionString)
echo "→ Contrôle de la clé Sparkle"
# La graine ne touche jamais le disque : elle passe par des tubes vers openssl.
[[ "$(tr -d '[:space:]' < "$SPARKLE_KEY_FILE" | base64 -d | wc -c | tr -d ' ')" == 32 ]] \
  || { echo "✗ Clé Sparkle invalide : base64 d'une graine Ed25519 de 32 octets attendu." >&2; exit 1; }
{ printf '302e020100300506032b657004220420' | xxd -r -p; tr -d '[:space:]' < "$SPARKLE_KEY_FILE" | base64 -d; } \
  | "$OPENSSL" pkey -inform DER -pubout -outform DER > "$WORK/pub.der"
DERIVED_PUB="$(tail -c 32 "$WORK/pub.der" | base64)"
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
latest = re.findall(r"^## [^\n]*macOS (\d+(?:\.\d+)*)", log, re.M)
if not latest or latest[0] != v:
    raise SystemExit(f"✗ macOS {v} n'est pas la version macOS la plus récente du CHANGELOG ({latest[0] if latest else 'aucune'}).")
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
grep -o 'sparkle:edSignature="[^"]*"' "$OUT/appcast.xml" | cut -d'"' -f2 | base64 -d > "$WORK/sig.bin"
"$OPENSSL" pkeyutl -verify -rawin -pubin -keyform DER -inkey "$WORK/pub.der" -in "$ZIP" -sigfile "$WORK/sig.bin" >/dev/null \
  || { echo "✗ La signature de l'appcast ne se vérifie pas avec la clé publique de l'app." >&2; exit 1; }

# Ne laisse aucune copie de l'app hors de l'installateur (évite les doublons Spotlight / « Ouvrir avec »)
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$APP" 2>/dev/null || true
rm -rf build
(cd "$OUT" && shasum -a 256 "Boite-a-outils-$VERSION.dmg" "Boite-a-outils-$VERSION.pkg" "Boite-a-outils-$VERSION.zip" > SHA256SUMS-macos.txt)

echo "✓ $DMG"
echo "✓ $PKG"
echo "✓ $ZIP + $OUT/appcast.xml"

echo "Étapes suivantes : publier la release $RELEASE_TAG avec le .zip, le .dmg et le .pkg, puis"
echo "  PUBLISH_APPCAST=1 RELEASE_TAG=$RELEASE_TAG ./make_installer.sh   # vérifie puis publie l'appcast, sans reconstruire"
