'use strict';
const path = require('node:path');
const deps = path.join(process.env.GITHUB_WORKSPACE, '.github', 'actions', 'preview-upload', 'node_modules', '@actions');
const core = require(path.join(deps, 'core'));
const { DefaultArtifactClient } = require(path.join(deps, 'artifact'));
async function main() {
  const root = path.join(process.env.RUNNER_TEMP, 'webview-probe');
  const apk = path.join(root, 'starling-webrtc-test.apk');
  const result = await new DefaultArtifactClient().uploadArtifact('starling-webrtc-diagnostic', [apk], root,
    {retentionDays: 30, compressionLevel: 0});
  core.notice(`Diagnostic APK artifact ${result.id}`);
}
main().catch(error => core.setFailed(error.message));
