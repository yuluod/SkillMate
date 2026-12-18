import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { buildLatestMetadata, REQUIRED_UPDATER_PLATFORMS } from "./generate-latest.mjs";
import { buildReleaseBody, extractChangelogSection } from "./generate-notes.mjs";
import { validateReleaseVersions } from "./validate-release.mjs";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

function readJson(relativePath) {
  return JSON.parse(readFileSync(resolve(repoRoot, relativePath), "utf8"));
}

function readText(relativePath) {
  return readFileSync(resolve(repoRoot, relativePath), "utf8");
}

function readCargoPackageVersion() {
  const cargoToml = readText("apps/tauri/src-tauri/Cargo.toml");
  const lines = cargoToml.split(/\r?\n/);
  const packageStart = lines.findIndex((line) => line.trim() === "[package]");
  assert.notEqual(packageStart, -1, "Cargo.toml 必须包含 [package] 区块");

  const packageLines = [];
  for (const line of lines.slice(packageStart + 1)) {
    if (line.startsWith("[") && line.endsWith("]")) {
      break;
    }
    packageLines.push(line);
  }

  const version = packageLines.join("\n").match(/^version\s*=\s*"([^"]+)"/m);
  assert.ok(version, "Cargo.toml [package] 必须声明 version");
  return version[1];
}

test("发布元数据版本必须保持一致", () => {
  const packageJson = readJson("apps/tauri/package.json");
  const tauriConfig = readJson("apps/tauri/src-tauri/tauri.conf.json");
  const cargoVersion = readCargoPackageVersion();

  assert.equal(readJson("apps/nsh/nsh.json").version, packageJson.version);
  assert.match(packageJson.version, /^\d+\.\d+\.\d+$/);
  assert.equal(tauriConfig.version, packageJson.version);
  assert.equal(cargoVersion, packageJson.version);
});

test("发布版本校验必须拒绝 tag 与双端版本不一致", () => {
  assert.throws(() => validateReleaseVersions({
    tagName: "v0.0.4",
    packageVersion: "0.0.4",
    tauriVersion: "0.0.4",
    rustVersion: "0.0.4",
    nshVersion: "0.0.3",
  }), /nshVersion/);
  assert.equal(
    validateReleaseVersions({
      tagName: "v0.0.4",
      packageVersion: "0.0.4",
      tauriVersion: "0.0.4",
      rustVersion: "0.0.4",
      nshVersion: "0.0.4",
    }),
    "0.0.4"
  );
  assert.throws(
    () => validateReleaseVersions({
      tagName: "v0.0.5",
      packageVersion: "0.0.4",
      tauriVersion: "0.0.5",
      rustVersion: "0.0.5",
      nshVersion: "0.0.5",
    }),
    /packageVersion/
  );
  assert.throws(
    () => validateReleaseVersions({
      tagName: "v0.0.4-beta.1",
      packageVersion: "0.0.4-beta.1",
      tauriVersion: "0.0.4-beta.1",
      rustVersion: "0.0.4-beta.1",
    }),
    /v<semver>/
  );
});

test("Release 应当从 CHANGELOG 提取对应版本的更新日志", () => {
  const changelog = `# 更新日志

## [Unreleased]

- 待发布内容

## [0.0.8] - 2026-08-15

### 新增

- 自动检查更新

## [0.0.7] - 2026-08-10

- 旧版本内容
`;

  assert.equal(extractChangelogSection(changelog, "v0.0.8"), "### 新增\n\n- 自动检查更新");
  const body = buildReleaseBody(changelog, "v0.0.8");
  assert.match(body, /^## 更新内容/);
  assert.match(body, /自动检查更新/);
  assert.match(body, /## 安装包/);
  assert.match(body, /SkillMate-Tauri_0.0.8_x64-setup.exe/);
  assert.match(body, /SkillMate-NSH-0.0.8-windows-x64-setup.exe/);
  assert.doesNotMatch(body, /待发布内容|旧版本内容/);
  assert.throws(() => extractChangelogSection(changelog, "v0.0.9"), /CHANGELOG\.md 缺少/);

  const repositoryNotes = extractChangelogSection(readText("CHANGELOG.md"), "v0.0.8");
  assert.match(repositoryNotes, /应用启动后自动检查/);
  assert.doesNotMatch(repositoryNotes, /^\[[^\]]+\]:/m);
});

test("latest.json 生成器必须输出完整平台并拒绝缺失签名", () => {
  const version = "0.0.4";
  const assetNames = [
    `SkillMate-Tauri_${version}_aarch64.app.tar.gz`,
    `SkillMate-Tauri_${version}_x64-setup.exe`,
    `SkillMate-Tauri_${version}_amd64.deb`,
    `SkillMate-Tauri-${version}-1.x86_64.rpm`,
  ];
  const assets = assetNames.flatMap((name, index) => [
    { id: index * 2 + 1, name },
    { id: index * 2 + 2, name: `${name}.sig` },
  ]);
  const installers = [
    `SkillMate-Tauri_${version}_aarch64.dmg`,
    `SkillMate-NSH-${version}-macos-arm64.zip`,
    `SkillMate-NSH-${version}-windows-x64-setup.exe`,
    `SkillMate-NSH-${version}-linux-x64.tar.gz`,
  ];
  assets.push(...installers.map((name) => ({ name })));
  const signatures = Object.fromEntries(assetNames.map((name) => [name, `signature-${name}`]));
  const metadata = buildLatestMetadata({
    release: { draft: true, body: "更新日志", assets },
    repository: "yuluod/SkillMate",
    tagName: `v${version}`,
    signatures,
    now: new Date("2026-07-12T00:00:00.000Z"),
  });

  for (const missing of installers) {
    assert.throws(() => buildLatestMetadata({
      release: { draft: true, assets: assets.filter(({ name }) => name !== missing) },
      repository: "yuluod/SkillMate",
      tagName: `v${version}`,
      signatures,
    }), /缺少 release asset/);
  }
  for (const { url, signature } of Object.values(metadata.platforms)) {
    assert.ok(url.includes("/SkillMate-Tauri"));
    assert.equal(signature, signatures[url.split("/").at(-1)]);
  }
  assert.equal(metadata.version, version);
  assert.equal(metadata.notes, "更新日志");
  assert.deepEqual(Object.keys(metadata.platforms).sort(), [...REQUIRED_UPDATER_PLATFORMS].sort());
  assert.throws(
    () => buildLatestMetadata({
      release: { draft: true, assets },
      repository: "yuluod/SkillMate",
      tagName: `v${version}`,
      signatures: {},
    }),
    /签名为空/
  );
});

test("安装界面标注客户端并保留原有安装标识", () => {
  const root = "apps/tauri/src-tauri";
  const { bundle, productName } = readJson(`${root}/tauri.conf.json`);
  assert.equal(productName, "SkillMate");
  assert.match(readText(`${root}/Info.plist`), /SkillMate Tauri/);
  assert.match(readText(`${root}/${bundle.windows.nsis.installerHooks}`), /Caption "SkillMate Tauri"/);
  for (const pkg of [bundle.linux.deb, bundle.linux.rpm]) {
    assert.ok(readText(`${root}/${pkg.desktopTemplate}`).includes("Name={{name}} Tauri"));
  }
  assert.equal(readJson("apps/nsh/nsh.json").name, "SkillMate NSH");
});

test("Tauri bundle identifier 不应使用 .app 结尾", () => {
  const tauriConfig = readJson("apps/tauri/src-tauri/tauri.conf.json");

  assert.equal(tauriConfig.identifier, "io.github.yuluod.skillmate");
  assert.ok(!tauriConfig.identifier.endsWith(".app"));
});

test("Windows 桌面程序不应打开控制台且 NSIS 必须使用产品图标", () => {
  const tauriConfig = readJson("apps/tauri/src-tauri/tauri.conf.json");
  const desktopEntry = readText("apps/tauri/src-tauri/src/main.rs");
  const cliEntry = readText("apps/cli/src/main.rs");

  assert.match(
    desktopEntry,
    /#!\[cfg_attr\(not\(debug_assertions\), windows_subsystem = "windows"\)\]/
  );
  // 独立命令行程序要输出到控制台，不能沿用桌面入口的 windows_subsystem 设置。
  assert.doesNotMatch(cliEntry, /windows_subsystem\s*=\s*"windows"/);
  assert.equal(tauriConfig.bundle.windows.nsis.installerIcon, "icons/icon.ico");
  assert.equal(tauriConfig.bundle.windows.nsis.uninstallerIcon, "icons/icon.ico");
});

test("桌面端必须注册可恢复主窗口并可退出的系统托盘", () => {
  const cargoToml = readText("apps/tauri/src-tauri/Cargo.toml");
  const appEntry = readText("apps/tauri/src-tauri/src/lib.rs");
  const trayModule = readText("apps/tauri/src-tauri/src/tray.rs");
  const frontendEntry = readText("apps/tauri/src/App.jsx");

  assert.match(cargoToml, /features\s*=\s*\["tray-icon"\]/);
  assert.match(appEntry, /#\[cfg\(desktop\)\]\s+tray::setup\(app\)\?/);
  assert.match(trayModule, /TrayIconBuilder::with_id\("skillmate-tray"\)/);
  assert.match(trayModule, /OPEN_MENU_ID => show_main_window\(app\)/);
  assert.match(trayModule, /SETTINGS_MENU_ID => dispatch_tray_action\(app, "settings"\)/);
  assert.match(trayModule, /CHECK_UPDATE_MENU_ID => dispatch_tray_action\(app, "check-update"\)/);
  assert.match(trayModule, /QUIT_MENU_ID => app\.exit\(0\)/);
  assert.match(trayModule, /WindowEvent::CloseRequested/);
  assert.match(trayModule, /TRAY_LANGUAGE_EVENT/);
  assert.match(trayModule, /localized_open\.set_text\(open_text\)/);
  assert.match(trayModule, /"Open SkillMate"/);
  assert.match(frontendEntry, /listen\("skillmate:tray-action"/);
  assert.match(frontendEntry, /emit\("skillmate:tray-language", language\)/);
  assert.match(frontendEntry, /payload === "settings"/);
  assert.match(frontendEntry, /payload === "check-update"/);
  assert.match(frontendEntry, /setSettingsTab\("app-update"\)/);
  assert.match(frontendEntry, /void checkAppUpdate\(\)/);
});

test("Tauri updater 配置必须生成签名更新包", () => {
  const tauriConfig = readJson("apps/tauri/src-tauri/tauri.conf.json");
  const capabilities = readJson("apps/tauri/src-tauri/capabilities/default.json");
  const cargoToml = readText("apps/tauri/src-tauri/Cargo.toml");
  const security = tauriConfig.app.security;

  assert.equal(tauriConfig.bundle.createUpdaterArtifacts, true);
  assert.equal(tauriConfig.bundle.targets, "all");
  assert.doesNotMatch(security.csp, /unsafe-eval/);
  assert.doesNotMatch(security.csp, /localhost:1420/);
  assert.match(security.devCsp, /unsafe-eval/);
  assert.match(security.devCsp, /localhost:1420/);
  assert.match(
    tauriConfig.plugins.updater.pubkey,
    /^dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6/
  );
  assert.deepEqual(tauriConfig.plugins.updater.endpoints, [
    "https://github.com/yuluod/SkillMate/releases/latest/download/latest.json",
  ]);
  assert.equal(tauriConfig.plugins.updater.windows.installMode, "passive");
  assert.ok(capabilities.permissions.includes("updater:default"));
  assert.ok(capabilities.permissions.includes("process:default"));
  assert.doesNotMatch(cargoToml, /features\s*=\s*\[[^\]]*"devtools"/);
  assert.doesNotMatch(cargoToml, /tauri-plugin-(?:shell|fs)/);
  assert.ok(capabilities.permissions.includes("dialog:allow-open"));
});

test("Release workflow 必须发布 updater metadata", () => {
  const workflow = readText(".github/workflows/tauri-release.yml");
  const generator = readText("scripts/release/generate-latest.mjs");
  const notesGenerator = readText("scripts/release/generate-notes.mjs");
  const publishStep = workflow.indexOf("Publish completed release");
  const metadataStep = workflow.indexOf("Generate updater metadata");
  const signatureCleanupStep = workflow.indexOf("Remove standalone updater signatures");
  const supplyChainStep = workflow.indexOf("Download release assets for supply-chain metadata");

  assert.match(workflow, /TAURI_SIGNING_PRIVATE_KEY/);
  assert.match(workflow, /缺少 updater 签名密钥/);
  assert.match(notesGenerator, /macOS Apple Silicon/);
  assert.match(notesGenerator, /Intel Mac 暂不作为 v0\.x 发布目标/);
  assert.match(workflow, /args: "--target aarch64-apple-darwin --bundles app,dmg"/);
  assert.equal((workflow.match(/includeUpdaterJson: true/g) || []).length, 0);
  assert.equal((workflow.match(/updaterJsonPreferNsis: true/g) || []).length, 0);
  assert.ok(publishStep >= 0, "Release workflow 必须包含发布 release 步骤");
  assert.ok(metadataStep >= 0, "Release workflow 必须包含 updater metadata 步骤");
  assert.ok(signatureCleanupStep >= 0, "Release workflow 必须删除独立 updater 签名附件");
  assert.ok(
    metadataStep < publishStep,
    "必须先在 draft release 中上传并校验 latest.json，最后再公开 release"
  );
  assert.ok(
    metadataStep < signatureCleanupStep && signatureCleanupStep < supplyChainStep,
    "必须先生成 latest.json，再删除 .sig，最后生成供应链元数据"
  );
  assert.match(workflow, /Generate updater metadata/);
  assert.match(generator, /release 已提前公开/);
  assert.match(workflow, /draft release 中未找到 latest\.json/);
  assert.match(workflow, /draft release 中仍存在独立 \.sig 附件/);
  assert.match(workflow, /scripts\/release\/validate-release\.mjs/);
  assert.match(workflow, /scripts\/release\/generate-notes\.mjs/);
  assert.match(workflow, /generate_release_notes=false/);
  assert.match(workflow, /git merge-base --is-ancestor/);
  assert.match(workflow, /拒绝覆盖正式 Release/);
  assert.match(workflow, /--target aarch64-apple-darwin/);
  assert.match(workflow, /SHA256SUMS/);
  assert.match(workflow, /skillmate-sbom\.spdx\.json/);
  assert.match(workflow, /actions\/attest@[0-9a-f]{40}/);
  assert.doesNotMatch(workflow, /actions\/attest-sbom@/);
  assert.match(workflow, /sbom-path: skillmate-sbom\.spdx\.json/);
  assert.doesNotMatch(
    workflow,
    /gh release upload[^\n]*skillmate-sbom\.spdx\.json/,
    "SBOM 应用于 attestation，但不应作为公开 Release Asset 上传"
  );
  assert.match(workflow, /actions\/attest-build-provenance@[0-9a-f]{40}/);
  assert.match(generator, /encodeURIComponent\(assetName\)/);
  assert.match(generator, /updater 签名为空/);
  for (const platform of [
    "darwin-aarch64",
    "darwin-aarch64-app",
    "windows-x86_64",
    "windows-x86_64-nsis",
    "linux-x86_64",
    "linux-x86_64-deb",
    "linux-x86_64-rpm",
  ]) {
    assert.match(generator, new RegExp(`"${platform}"`));
  }
});

test("普通 CI 必须覆盖前端、格式、Clippy 和 Rust 测试", () => {
  const workflow = readText(".github/workflows/tauri-ci.yml");
  const platformTestStart = workflow.indexOf("  platform-test:");

  assert.match(workflow, /pull_request:/);
  assert.match(workflow, /branches:\s*\n\s*- main/);
  assert.match(workflow, /pnpm frontend:test/);
  assert.match(workflow, /pnpm frontend:build/);
  const core = readText(".github/workflows/core-ci.yml");
  assert.match(readText(".github/workflows/repo-ci.yml"), /\.\/actionlint/);
  assert.match(workflow, /windows-2022/);
  assert.match(workflow, /macos-15/);
  assert.ok(platformTestStart >= 0, "普通 CI 必须包含跨平台测试 job");
  const platformTest = workflow.slice(platformTestStart);
  const coreTest = "cargo test --manifest-path crates/skillmate-core/Cargo.toml --locked --no-fail-fast";
  assert.ok(core.includes(coreTest));
  assert.match(core, /os: \[ubuntu-22.04, macos-15, windows-2022\]/);
  assert.ok(core.includes("cargo fmt --manifest-path crates/skillmate-core/Cargo.toml -- --check"));
  assert.ok(core.includes("cargo clippy --manifest-path crates/skillmate-core/Cargo.toml --all-targets --locked -- -D warnings"));
  assert.equal(readText(".github/workflows/tauri-release.yml").split(coreTest).length - 1, 3);
  assert.match(platformTest, /cargo test --manifest-path apps\/tauri\/src-tauri\/Cargo\.toml --locked --no-fail-fast/);
  assert.match(workflow, /cargo fmt --manifest-path apps\/tauri\/src-tauri\/Cargo\.toml -- --check/);
  assert.match(workflow, /cargo clippy --manifest-path apps\/tauri\/src-tauri\/Cargo\.toml --all-targets --locked -- -D warnings/);
  assert.match(workflow, /cargo test --manifest-path apps\/tauri\/src-tauri\/Cargo\.toml --locked --no-fail-fast/);
});

test("客户端独立构建，共享核心改动同时触发三端验证", () => {
  for (const [client, other] of [["nsh", "tauri"], ["tauri", "nsh"], ["cli", "tauri"]]) {
    const ci = readText(`.github/workflows/${client}-ci.yml`);
    for (const path of [`apps/${client}/**`, "crates/skillmate-core/**"]) {
      assert.equal(ci.split(`"${path}"`).length - 1, 2);
    }
    assert.ok(!ci.includes(`apps/${other}/**`));
  }
  // Core、CLI 与 Tauri 同属根 Cargo workspace，根清单和锁文件的变更要一起验证。
  for (const client of ["core", "cli", "tauri"]) {
    const ci = readText(`.github/workflows/${client}-ci.yml`);
    for (const path of ["Cargo.toml", "Cargo.lock"]) {
      assert.equal(ci.split(`"${path}"`).length - 1, 2);
    }
  }
  assert.ok(!readText(".github/workflows/tauri-ci.yml").includes("apps/cli/**"));
  assert.ok(!readText(".github/workflows/nsh-ci.yml").includes("apps/cli/**"));
  const release = readText(".github/workflows/nsh-release.yml");
  assert.match(release, /workflow_call:/);
  assert.doesNotMatch(release, /gh release create|contents: write|nsh-v/);
  assert.equal(release.split("SkillMate-NSH-").length - 1, 3);
  const tauri = readText(".github/workflows/tauri-release.yml");
  assert.ok(tauri.includes("uses: ./.github/workflows/nsh-release.yml"));
  assert.match(tauri, /publish-release:[^]*?needs:[^]*?- build-nsh/);
  assert.ok(tauri.includes('name="SkillMate-Tauri${name#SkillMate}"'));
  const merge = tauri.indexOf('gh release upload "$TAG_NAME" packages/SkillMate-NSH-');
  assert.ok(merge > 0 && merge < tauri.indexOf("Generate updater metadata"));
  assert.equal(tauri.split("projectPath: apps/tauri").length - 1, 3);
  assert.ok(tauri.includes('"v*"'));
});

test("工作流 Action 必须固定完整提交 SHA", () => {
  for (const path of [".github/workflows/repo-ci.yml", ".github/workflows/tauri-ci.yml", ".github/workflows/tauri-release.yml", ".github/workflows/core-ci.yml", ".github/workflows/cli-ci.yml", ".github/workflows/nsh-ci.yml", ".github/workflows/nsh-release.yml"]) {
    const workflow = readText(path);
    const uses = [...workflow.matchAll(/^\s*(?:- )?uses:\s*([^\s#]+)/gm)].map((match) => match[1]);
    assert.ok(uses.length > 0, `${path} 必须包含 Action`);
    for (const action of uses) {
      assert.match(action, /^(?:\.\/|[^@]+@[0-9a-f]{40}$)/, `${path} 未固定 Action: ${action}`);
    }
  }
});

test("公开仓库必须提供完整许可证、贡献与安全治理文件", () => {
  const license = readText("LICENSE");
  const packageJson = readJson("package.json");
  const toolchain = readText("rust-toolchain.toml");
  const dependabot = readText(".github/dependabot.yml");

  assert.match(license, /GNU AFFERO GENERAL PUBLIC LICENSE/);
  assert.match(license, /END OF TERMS AND CONDITIONS/);
  assert.ok(license.length > 30_000);
  assert.match(readText("SECURITY.md"), /Report a vulnerability/);
  assert.match(readText("CONTRIBUTING.md"), /cargo clippy/);
  // 三处版本声明互相应一致，避免升级时漏改某个文件。
  const nodeChannel = readText(".nvmrc").trim();
  assert.match(nodeChannel, /^\d+(?:\.\d+){0,2}$/);
  assert.equal(packageJson.engines.node, `^${nodeChannel}`);
  assert.equal(packageJson.devEngines.runtime.version, `^${nodeChannel}`);
  const rustVersion = toolchain.match(/^channel\s*=\s*"([^"]+)"/m);
  assert.ok(rustVersion, "rust-toolchain.toml 必须声明 channel");
  const escapedRustVersion = rustVersion[1].replaceAll(".", "\\.");
  assert.match(readText("CONTRIBUTING.md"), new RegExp(`Rust ${escapedRustVersion}`));
  for (const path of [".github/workflows/tauri-ci.yml", ".github/workflows/tauri-release.yml"]) {
    assert.match(
      readText(path),
      new RegExp(`RUST_VERSION: ${escapedRustVersion}`),
      `${path} 的 RUST_VERSION 必须与 rust-toolchain.toml 一致`,
    );
  }
  assert.match(dependabot, /package-ecosystem: npm/);
  assert.match(dependabot, /package-ecosystem: cargo/);
  assert.match(dependabot, /package-ecosystem: github-actions/);
});
