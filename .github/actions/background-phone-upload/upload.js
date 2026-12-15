'use strict';
const fs = require('node:fs');
const path = require('node:path');
const deps = path.join(process.env.GITHUB_WORKSPACE, '.github', 'actions', 'preview-upload', 'node_modules', '@actions');
const core = require(path.join(deps, 'core'));
const { DefaultArtifactClient } = require(path.join(deps, 'artifact'));
async function main() {
  const kind = process.env.BACKGROUND_BUILD_KIND;
  if (!['export', 'test'].includes(kind)) throw new Error('Unexpected build kind');
  const root = path.join(process.env.RUNNER_TEMP, 'phone-artifact');
  const name = kind === 'export' ? 'starling-preview-resources-export-0.9.2.apk' : 'starling-background-test-0.9.2.apk';
  const apk = path.join(root, name);
  const checksum = path.join(root, 'SHA256SUMS.txt');
  for (const f of [apk, checksum]) if (!fs.statSync(f).isFile()) throw new Error(`Missing ${f}`);
  const result = await new DefaultArtifactClient().uploadArtifact(
    kind === 'export' ? 'starling-preview-resource-export' : 'starling-background-isolated-test',
    [apk, checksum], root, {retentionDays: 30, compressionLevel: 0});
  core.notice(`Uploaded ${kind} APK: artifact ${result.id}`);
}
main().catch((error) => core.setFailed(error.message));
