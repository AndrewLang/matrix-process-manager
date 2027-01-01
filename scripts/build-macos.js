const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");
const root = path.resolve(__dirname, "..");
const native = path.join(root, "src-tauri");
const { version } = require("../package.json");

function run(command, args) {
    const result = spawnSync(command, args, { cwd: native, stdio: "inherit" });
    if (result.error) throw result.error;
    if (result.status !== 0) throw new Error(`${command} failed (${result.status})`);
}

if (process.platform !== "darwin") {
    throw new Error("macOS packaging must run on macOS with Xcode command-line tools installed.");
}

for (const target of ["aarch64-apple-darwin", "x86_64-apple-darwin"]) {
    run("cargo", ["build", "--release", "--locked", "--target", target]);
}
const app = path.join(native, "target", "bundle", "Prism.app");
const contents = path.join(app, "Contents");
const executable = path.join(contents, "MacOS", "prism");
fs.mkdirSync(path.dirname(executable), { recursive: true });
fs.mkdirSync(path.join(contents, "Resources"), { recursive: true });
run("lipo", ["-create",
    path.join(native, "target", "aarch64-apple-darwin", "release", "prism"),
    path.join(native, "target", "x86_64-apple-darwin", "release", "prism"),
    "-output", executable]);
fs.copyFileSync(path.join(native, "icons", "icon.icns"), path.join(contents, "Resources", "icon.icns"));
fs.writeFileSync(path.join(contents, "Info.plist"), `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Prism</string>
<key>CFBundleDisplayName</key><string>Prism</string>
<key>CFBundleIdentifier</key><string>com.andrewlang.prism</string>
<key>CFBundleExecutable</key><string>prism</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
`);
run("codesign", ["--force", "--deep", "--options", "runtime", "--sign", process.env.APPLE_SIGNING_IDENTITY || "-", app]);
console.log(`Built ${app}`);
