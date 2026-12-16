// Write Casks/upto.rb for a release, from its SHA256SUMS.txt:
//   node scripts/update-cask.mjs 0.1.0 path/to/SHA256SUMS.txt
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const v = (process.argv[2] ?? "").replace(/^v/, "");
const sums = readFileSync(process.argv[3], "utf8");
const sha = (name) => {
  const line = sums.split("\n").find((l) => l.trim().endsWith(` ${name}`) || l.trim().endsWith(`*${name}`));
  if (!line) throw new Error(`${name} is not in SHA256SUMS.txt`);
  return line.split(/\s+/)[0];
};
const arm = sha(`Upto_${v}_aarch64.dmg`);
const intel = sha(`Upto_${v}_x64.dmg`);

mkdirSync("Casks", { recursive: true });
writeFileSync(
  "Casks/upto.rb",
  `# Homebrew cask for Upto. Updated by the release workflow; do not edit by hand.
#   brew tap bete7512/upto https://github.com/bete7512/upto
#   brew trust --cask bete7512/upto/upto
#   brew install --cask bete7512/upto/upto
cask "upto" do
  arch arm: "aarch64", intel: "x64"

  version "${v}"
  sha256 arm:   "${arm}",
         intel: "${intel}"

  url "https://github.com/bete7512/upto/releases/download/v#{version}/Upto_#{version}_#{arch}.dmg"
  name "Upto"
  desc "Private, local timeline of your computer use"
  homepage "https://github.com/bete7512/upto"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on :macos

  app "Upto.app"
  binary "#{appdir}/Upto.app/Contents/MacOS/upto"

  # Upto is ad-hoc signed, not notarized yet.
  postflight_steps do
    run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{appdir}}/Upto.app"], must_succeed: false
  end

  zap trash: [
    "~/Library/Application Support/upto",
    "~/Library/Caches/io.github.bete7512.upto",
    "~/Library/LaunchAgents/io.github.bete7512.upto.plist",
    "~/Library/WebKit/io.github.bete7512.upto",
  ]
end
`,
);
console.log(`Casks/upto.rb updated to ${v}`);
