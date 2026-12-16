// Release notes for a tag: the matching CHANGELOG.md section plus install notes.
//   node scripts/release-notes.mjs v0.1.0
import { readFileSync } from "node:fs";

const v = (process.argv[2] ?? "").replace(/^v/, "");
const log = readFileSync("CHANGELOG.md", "utf8");
const start = log.search(new RegExp(`^## \\[${v.replace(/\./g, "\\.")}\\]`, "m"));
let section = "";
if (start >= 0) {
  const rest = log.slice(start).split("\n").slice(1).join("\n");
  const end = rest.search(/^(## )?\[/m);
  section = (end >= 0 ? rest.slice(0, end) : rest).trim();
}

console.log(`${section || "See CHANGELOG.md for what changed."}

## Install

| OS | File |
|---|---|
| Ubuntu / Debian | \`upto_${v}_amd64.deb\` (or \`_arm64.deb\`): \`sudo apt install ./upto_${v}_amd64.deb\` |
| Fedora / openSUSE | \`upto-${v}-1.x86_64.rpm\` (or \`.aarch64.rpm\`): \`sudo dnf install ./upto-${v}-1.x86_64.rpm\` |
| macOS (Apple Silicon) | \`Upto_${v}_aarch64.dmg\` |
| macOS (Intel) | \`Upto_${v}_x64.dmg\` |
| Windows | \`Upto_${v}_x64-setup.exe\` (for your user only) |

The installers are not code-signed yet:

- **macOS:** the app is ad-hoc signed. After copying it to Applications, run
  \`xattr -dr com.apple.quarantine /Applications/Upto.app\` once, or right-click it and choose Open.
- **Windows:** SmartScreen may warn about an unknown publisher: choose More info, then Run anyway.

Checksums are in \`SHA256SUMS.txt\`.`);
