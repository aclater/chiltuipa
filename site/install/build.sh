#!/bin/bash
# Makes the install page from the answer of GitHub's API for a release.
#   site/install/build.sh RELEASE.json OUTPUT-FOLDER
# RELEASE.json is `gh api repos/OWNER/REPO/releases/latest`. Version, date, file names, sizes and checksums
# all come from it; nothing about a version is in this folder. A file that the release lacks drops the
# line of its block (the block says the file is missing) and the script ends with status 3 AFTER writing
# the page, so the workflow can publish what is there and still turn red. Needs bash and jq.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
json=${1:?release.json}; out=${2:?output folder}
. "$here/config.env"
mkdir -p "$out"
tag=$(jq -er .tag_name "$json"); version=${tag#v}
rawdate=$(jq -er .published_at "$json"); date=${rawdate%%T*}
# Everything from the answer is checked against a strict pattern before it is used; one that does not match is
# refused (tag and date: no page at all, status 2; a file: it counts as missing). Nothing from the answer is
# written into the page unchecked, and the lines to copy are escaped as well.
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-rc[0-9]+)?$ ]] || { echo "install page: refused, the tag '$tag' is not of the form v1.2.3 or v1.2.3-rc1" >&2; exit 2; }
[[ $rawdate =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]{8}Z$ ]] || { echo "install page: refused, the date is not of the form YYYY-MM-DDTHH:MM:SSZ" >&2; exit 2; }
missing=()

# asset KEY REGEX: sets a_name a_size a_sha a_url, returns 1 when the release has no such file
asset() {
    local row
    row=$(jq -r --arg re "$2" '[.assets[] | select(.name | test($re))][0] // empty | [.name, .size, (.digest // "-"), .browser_download_url] | @tsv' "$json")
    if [ -z "$row" ]; then missing+=("$1"); a_name=; return 1; fi
    IFS=$'\t' read -r a_name a_size a_sha a_url <<< "$row"
    a_sha=${a_sha#sha256:}
    if ! [[ $a_name =~ ^[A-Za-z0-9._+-]+$ && $a_size =~ ^[0-9]+$ && $a_url == "https://github.com/$REPO/releases/download/$tag/$a_name" ]]; then
        missing+=("$1 (refused: name, size or address does not match the pattern)"); a_name=; return 1
    fi
    if ! [[ $a_sha =~ ^[0-9a-f]{64}$ ]]; then missing+=("$1 (no checksum)"); a_name=; return 1; fi
    a_mb=$(awk -v s="$a_size" 'BEGIN { printf "%.1f", s/1048576 }')
    return 0
}
esc() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }
# block ID TITLE: starts a block of one system; endblock closes it
block() { printf '<details open id="%s" data-system="%s">\n<summary>%s</summary>\n' "$1" "$1" "$2"; }
endblock() { printf '</details>\n'; }
code() { printf '<pre tabindex="0" role="region" aria-label="commands to copy"><code>%s</code></pre>\n' "$(esc)"; }
gone() { printf '<p class="warn">This file is not on the latest release (%s). Use another block, or the <a href="https://github.com/%s/releases/latest">release page</a>.</p>\n' "$1" "$REPO"; }
fileinfo() { printf '<p class="meta">%s, %s MB, SHA-256 <code>%s</code></p>\n' "$a_name" "$a_mb" "$a_sha"; }
# download NAME: the commands that fetch a file and check it (no pipe into a shell)
download() { printf 'curl -fLO %s\necho "%s  %s" | sha256sum -c -\n' "$a_url" "$a_sha" "$a_name"; }

{
cat <<HTML
<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="color-scheme" content="light dark">
<title>Install chiltuipa $version</title>
<meta name="description" content="chiltuipa, a terminal interface for the Chilpa music player: install it on Fedora, Debian, Ubuntu, Arch, openSUSE, RHEL and any Linux.">
<link rel="icon" href="icon.png">
<style>
$(cat "$here/style.css")
</style>
</head>
<body>
<header>
<img src="icon.png" width="64" height="64" alt="">
<div><h1>chiltuipa</h1>
<p>A terminal interface for the Chilpa music player: your library, search, queue and playback with the keyboard, in any terminal.</p></div>
</header>
<main>
<p class="version">Version <strong>$version</strong>, released $date. x86_64 Linux. <a href="https://github.com/$REPO/releases/tag/$tag">Release notes</a></p>
<img class="shot" src="chiltuipa.png" width="1000" alt="chiltuipa in a terminal: a list of albums on the left, the songs of the selected album on the right, and the player line at the bottom.">

<h2 id="system">Your system</h2>
<p>Pick your system. Each block has the lines to copy. They download the file, check its checksum, and install it with your system's own tool. Nothing is piped into a shell.</p>
HTML

block fedora "Fedora"
printf '<p>Fedora 44 and 45. The COPR repository follows every release, so <code>sudo dnf update</code> keeps chiltuipa current.</p>\n'
printf 'sudo dnf copr enable %s\nsudo dnf install chiltuipa\n' "$COPR" | code
endblock

block debian "Debian, Ubuntu, Linux Mint"
printf '<p>Tried on Debian 12, Debian 13 and Ubuntu 24.04. Linux Mint 22 is built on Ubuntu 24.04 and should work the same; it was not tried on Mint itself. Ubuntu 22.04 and Linux Mint 21: use the AppImage below, their PipeWire and SQLite are too old for the deb (apt says so and installs nothing).</p>\n'
if asset deb '^chiltuipa_.*_amd64\.deb$'; then
    { download; printf 'sudo apt install ./%s\n' "$a_name"; } | code; fileinfo
else gone "deb"; fi
endblock

block arch "Arch Linux, Manjaro"
printf '<p>Tried on Arch Linux. Manjaro shares its base; it was not tried on Manjaro itself.</p>\n'
asset appimage '^chiltuipa-.*-x86_64\.AppImage$' && have_ai=1 || have_ai=0
if [ "$AUR" = 1 ]; then
    printf '<p>From the AUR (build from the release archive):</p>\n'
    printf 'yay -S chiltuipa-bin\n' | code
elif [ $have_ai = 1 ]; then
    printf '<p>The AUR package is not published yet. Until then use the AppImage; the sound libraries come from your system.</p>\n'
    { printf 'sudo pacman -S --needed alsa-lib libpipewire libpulse bubblewrap\n'; download; printf 'chmod +x %s\n./%s\n' "$a_name" "$a_name"; } | code; fileinfo
else gone "AppImage"; fi
endblock

block opensuse "openSUSE Leap and Tumbleweed"
printf '<p>Tried on Leap 15.6 and Tumbleweed, with the AppImage.</p>\n'
if asset appimage '^chiltuipa-.*-x86_64\.AppImage$'; then
    { printf 'sudo zypper install libasound2 libpipewire-0_3-0 libpulse0 libdbus-1-3 bubblewrap\n'; download; printf 'chmod +x %s\n./%s\n' "$a_name" "$a_name"; } | code; fileinfo
else gone "AppImage"; fi
endblock

block rhel "RHEL, AlmaLinux, Rocky Linux"
printf '<p>Tried on AlmaLinux 9 and 10 and Rocky Linux 9 and 10, with the AppImage (RHEL 9 has an SQLite too old for the archive). RHEL itself was not tried: AlmaLinux and Rocky are built from the same sources and stand in for it.</p>\n'
if asset appimage '^chiltuipa-.*-x86_64\.AppImage$'; then
    { printf 'sudo dnf install alsa-lib pipewire-libs pulseaudio-libs dbus-libs bubblewrap\n'; download; printf 'chmod +x %s\n./%s\n' "$a_name" "$a_name"; } | code; fileinfo
else gone "AppImage"; fi
endblock

block appimage "Any Linux: AppImage"
printf '<p>One file for any x86_64 Linux with glibc 2.34 or newer. It starts in the terminal you call it from. It uses your system'"'"'s sound libraries. Without FUSE, start it with <code>--appimage-extract-and-run</code>. It can update itself with AppImageUpdate.</p>\n'
if asset appimage '^chiltuipa-.*-x86_64\.AppImage$'; then
    { download; printf 'chmod +x %s\n./%s\n# without FUSE:\n./%s --appimage-extract-and-run\n' "$a_name" "$a_name" "$a_name"; } | code; fileinfo
else gone "AppImage"; fi
endblock

block flatpak "Flatpak"
printf '<p>Any distribution with Flatpak. Not on Flathub yet, so you install the file.</p>\n'
if asset flatpak '^io\.github\.chiltuipa\.Chiltuipa-.*\.x86_64\.flatpak$'; then
    { download; printf 'flatpak install --user ./%s\nflatpak run io.github.chiltuipa.Chiltuipa\n' "$a_name"; } | code; fileinfo
else gone "Flatpak"; fi
endblock

block archive "Archive (tar.gz)"
printf '<p>The program alone, for glibc 2.34 or newer. You install its libraries yourself (the list is in the <a href="https://github.com/%s#the-plain-archive">README</a>).</p>\n' "$REPO"
if asset tar '^chiltuipa-.*-x86_64-linux\.tar\.gz$'; then
    { download; printf 'tar -xzf %s\n./%s/chiltuipa\n' "$a_name" "${a_name%.tar.gz}"; } | code; fileinfo
else gone "archive"; fi
endblock

cat <<HTML
<h2 id="other">Mac and Windows</h2>
<p>Coming. Progress is in <a href="$MAC_ISSUE">the macOS issue</a> and <a href="$WINDOWS_ISSUE">the Windows issue</a>.</p>

<h2 id="first">The first three steps</h2>
<ol>
<li>Add your music once: <code>chiltuipa --add ~/Music</code> (Flatpak: <code>flatpak run io.github.chiltuipa.Chiltuipa --add ~/Music</code>).</li>
<li>Start it: <code>chiltuipa</code>. Press <kbd>?</kbd> for the keys and <kbd>Enter</kbd> on a song to play it.</li>
<li>Quit with <kbd>Ctrl</kbd>+<kbd>q</kbd>. Everything else is in the <a href="https://github.com/$REPO/blob/main/docs/guide.md">guide</a>.</li>
</ol>

<h2 id="update">Update and remove</h2>
<ul>
<li>Fedora: <code>sudo dnf update</code>; remove with <code>sudo dnf remove chiltuipa</code>.</li>
<li>Debian, Ubuntu, Mint: install the newer file with <code>sudo apt install ./FILE</code>; remove with <code>sudo apt purge chiltuipa</code>.</li>
<li>AppImage: run AppImageUpdate on the file, or download the new one; remove by deleting the file.</li>
<li>Flatpak: install the newer file the same way; remove with <code>flatpak uninstall io.github.chiltuipa.Chiltuipa</code>.</li>
<li>Your library and settings are kept. The guide says how to <a href="https://github.com/$REPO/blob/main/docs/guide.md#remove-everything">remove everything</a>.</li>
</ul>

<h2 id="checksums">Checksums</h2>
<p>Each block shows the SHA-256 of its file, read from the release. All of them are also in the file <code>SHA256SUMS</code> on the <a href="https://github.com/$REPO/releases/tag/$tag">release page</a>.</p>
</main>
<footer><p>chiltuipa is an independent project, not part of Chilpa. <a href="https://github.com/$REPO">Source and issues</a>. No cookies, no tracking, no scripts or fonts from elsewhere.</p></footer>
<script>
(function () {
  var ua = navigator.userAgent.toLowerCase(), want = null;
  var map = [["fedora","fedora"],["ubuntu","debian"],["debian","debian"],["mint","debian"],["arch","arch"],["manjaro","arch"],["suse","opensuse"],["rhel","rhel"],["alma","rhel"],["rocky","rhel"]];
  for (var i = 0; i < map.length; i++) { if (ua.indexOf(map[i][0]) >= 0) { want = map[i][1]; break; } }
  if (!want && ua.indexOf("linux") >= 0) { want = "appimage"; }
  if (!want) { return; }
  var blocks = document.querySelectorAll("details[data-system]");
  for (var j = 0; j < blocks.length; j++) { if (blocks[j].getAttribute("data-system") !== want) { blocks[j].removeAttribute("open"); } }
})();
</script>
</body>
</html>
HTML
} > "$out/index.html"

cp "$here/icon.png" "$here/chiltuipa.png" "$out/"
touch "$out/.nojekyll"
if [ ${#missing[@]} -gt 0 ]; then
    printf '%s\n' "${missing[@]}" | sort -u > "$out/MISSING"
    echo "install page: the release $tag lacks: $(sort -u "$out/MISSING" | tr '\n' ' ')" >&2
    exit 3
fi
rm -f "$out/MISSING"
echo "install page for $tag written to $out/index.html"
