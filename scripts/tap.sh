#!/usr/bin/env bash
# Writes the Homebrew cask (macOS) and formula (Linux) of a release: tap.sh TAG DIR URL.
# DIR holds the release's files and SHA256SUMS; URL is where the release serves them.
set -euo pipefail
tag=${1:?usage: tap.sh TAG DIR URL}
dir=${2:?usage: tap.sh TAG DIR URL}
url=${3:?usage: tap.sh TAG DIR URL}
version=${tag#v}

sum() {
  local found
  found=$(awk -v a="$1" '$2 == a { print $1 }' "$dir/SHA256SUMS")
  [ -n "$found" ] || { echo "tap.sh: no sum for $1 in $dir/SHA256SUMS" >&2; exit 1; }
  echo "$found"
}

mac_arm=$(sum cairn-desktop-macos-aarch64.dmg)
mac_intel=$(sum cairn-desktop-macos-x86_64.dmg)
linux_arm=$(sum "cairn-$tag-linux-arm64.tar.gz")
linux_intel=$(sum "cairn-$tag-linux-amd64.tar.gz")

mkdir -p "$dir/Casks" "$dir/Formula"
cat >"$dir/Casks/cairn.rb" <<CASK
cask "cairn" do
  arch arm: "aarch64", intel: "x86_64"

  version "$version"
  sha256 arm:   "$mac_arm",
         intel: "$mac_intel"

  url "$url/cairn-desktop-macos-#{arch}.dmg"
  name "cairn"
  desc "Personal objective and task manager: a command line, an MCP server and a board"
  homepage "https://github.com/vonglasow/cairn"

  app "cairn.app"
  binary "#{appdir}/cairn.app/Contents/MacOS/cairn"

  postflight do
    system_command "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "#{appdir}/cairn.app"]
  end

  caveats <<~EOS
    cairn carries its Claude Code plugin. To use it, once:
      cairn plugin write
  EOS
end
CASK

cat >"$dir/Formula/cairn.rb" <<FORMULA
class Cairn < Formula
  desc "Personal objective and task manager: a command line, an MCP server and a board"
  homepage "https://github.com/vonglasow/cairn"
  version "$version"
  depends_on :linux

  on_arm do
    url "$url/cairn-$tag-linux-arm64.tar.gz"
    sha256 "$linux_arm"
  end
  on_intel do
    url "$url/cairn-$tag-linux-amd64.tar.gz"
    sha256 "$linux_intel"
  end

  def install
    bin.install "cairn"
  end

  def caveats
    <<~EOS
      cairn carries its Claude Code plugin. To use it, once:
        cairn plugin write
    EOS
  end

  test do
    assert_match "$version", shell_output("#{bin}/cairn --version")
  end
end
FORMULA
