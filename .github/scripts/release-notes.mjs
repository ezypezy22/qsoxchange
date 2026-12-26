// The release notes for the version in src-tauri/tauri.conf.json: how to install, then
// that version's section of CHANGELOG.md (from its "## [VERSION]" heading to the next
// version's). Writes release-notes.md, and prints it.
// Usage: node .github/scripts/release-notes.mjs
import fs from "node:fs";

const v = JSON.parse(fs.readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
const log = fs.readFileSync("CHANGELOG.md", "utf8").replace(/\r\n/g, "\n");
const repo = process.env.GITHUB_REPOSITORY || "ezypezy22/qsoxchange";

let changes = "";
const start = log.indexOf(`## [${v}]`);
if (start >= 0) {
  const body = log.slice(log.indexOf("\n", start) + 1);
  const end = body.search(/^## \[/m);
  // The changelog's "### Added" and so on sit under "What's new" here.
  changes = (end >= 0 ? body.slice(0, end) : body).trim().replace(/^### /gm, "#### ");
}

const notes = `## QSOXchange ${v}

### Install

| Your computer | Download |
|---|---|
| **Windows** | \`QSOXchange_${v}_x64-setup.exe\` (or the \`.msi\`) |
| **Linux** | \`QSOXchange_${v}_amd64.AppImage\`, \`.deb\` or \`QSOXchange-${v}-1.x86_64.rpm\` |
| **macOS** | \`QSOXchange_${v}_universal.dmg\`, if it's been built for this version |
| **Android** phone or tablet | \`QSOXchange_${v}_android-arm64.apk\` (Android 8 or later) |

Windows may show a SmartScreen warning: choose **More info, Run anyway**. On macOS, the first time, right-click the app and choose **Open**. On Android, open the APK on the phone and allow installing from your browser (or Files) when it asks; a newer one installs over it, keeping your logs.

### What's new

${changes || "See the changelog."}

The full list of changes is in the [changelog](https://github.com/${repo}/blob/main/CHANGELOG.md).
`;
fs.writeFileSync("release-notes.md", notes);
console.log(notes);
