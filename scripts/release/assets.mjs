export function releaseAssets(version) {
  return {
    tauri: {
      dmg: `SkillMate-Tauri_${version}_aarch64.dmg`,
      macApp: `SkillMate-Tauri_${version}_aarch64.app.tar.gz`,
      windowsNsis: `SkillMate-Tauri_${version}_x64-setup.exe`,
      linuxDeb: `SkillMate-Tauri_${version}_amd64.deb`,
      linuxRpm: `SkillMate-Tauri-${version}-1.x86_64.rpm`,
    },
    nsh: {
      mac: `SkillMate-NSH-${version}-macos-arm64.zip`,
      windows: `SkillMate-NSH-${version}-windows-x64-setup.exe`,
      linux: `SkillMate-NSH-${version}-linux-x64.tar.gz`,
    },
  };
}
