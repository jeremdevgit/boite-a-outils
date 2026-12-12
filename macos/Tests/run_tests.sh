#!/bin/zsh
# Compile et lance les tests fonctionnels (aucune donnée personnelle n'est modifiée).
set -e
cd "$(dirname "$0")/.."
OUT=$(mktemp -d)
(cd .. && swift package resolve >/dev/null)
FW="$(find ../.build/artifacts -type d -path '*macos-arm64_x86_64/Sparkle.framework' | head -1)"
sed 's/^@main//' Sources/App.swift > "$OUT/AppSansMain.swift"
swiftc -Onone -swift-version 5 -target arm64-apple-macos14 -F "${FW:h}" -framework Sparkle -Xlinker -rpath -Xlinker "${FW:h}" \
  $(ls Sources/*.swift | grep -v '/App.swift') "$OUT/AppSansMain.swift" Tests/main.swift -o "$OUT/tests"
"$OUT/tests"
python3 Tests/archive-option-boundary.py
